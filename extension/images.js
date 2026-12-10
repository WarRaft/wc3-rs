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
 *
 * Edit (the viewer's): crop to a part dragged over the picture, trim
 * edges that are all alike, make it square, rotate, flip, resize (to a
 * size, to powers of two, to an icon's), each change undone and done
 * again; saved into the file in its format (through the server's
 * conversion), or as another file and format. The page does the changes.
 *
 * Remove Background (the viewer's): the picture cut as it's set, again
 * as a setting changes (`rmbg.js`'s `previewer`); see `rmbg.js`.
 *
 * As Icon (the viewer's) shows every set's icons made from the picture
 * (`server/src/icons.rs`), and the icon's settings in its `.bni` (the
 * picture's name, `.bni`): the page's changes are lines of that file's
 * `[icon]` section — written in its editor when it's open (not saved),
 * else on disk — and the preview follows the file's text as edited.
 */

const path = require('path')
const {window, workspace, commands, Uri, RelativePattern, ProgressLocation, FileType, WorkspaceEdit, Range} = require('vscode')
const {kitHead} = require('./webview-kit')

/**
 * `text` (an icon's `.bni`) with `key=value` in its `[icon]` section: the
 * line there written over, else added at the section's end (the section
 * added when there's none); an empty value takes the line out. The rest
 * of the text as it is.
 * @param {string} text
 * @param {string} key
 * @param {string} value
 */
function withSetting(text, key, value) {
    const lines = text.length ? text.replace(/\r?\n$/, '').split(/\r?\n/) : []
    let head = lines.findIndex(l => /^\s*\[icon\]\s*$/i.test(l))
    if (head < 0) {
        if (!value) return text
        if (lines.length && lines[lines.length - 1].trim()) lines.push('')
        lines.push('[icon]')
        head = lines.length - 1
    }
    let end = lines.findIndex((l, i) => i > head && /^\s*\[/.test(l))
    if (end < 0) end = lines.length
    const at = lines.findIndex((l, i) => i > head && i < end && new RegExp(`^${key.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}\\s*=`, 'i').test(l))
    if (!value) {
        if (at >= 0) lines.splice(at, 1)
    } else if (at >= 0) lines[at] = `${key}=${value}`
    else {
        // After the section's last line that isn't empty.
        let last = end
        while (last - 1 > head && !lines[last - 1].trim()) last--
        lines.splice(last, 0, `${key}=${value}`)
    }
    return lines.join('\n') + '\n'
}

/** Grid Cut's: where the last grid the viewer saved with is kept. */
const LAST_GRID = 'wc3.gridCut.last'
/** The viewer's last zoom mode, `fit` or `1` (1:1): a picture opened next starts in it. */
const LAST_ZOOM = 'wc3.image.zoom'

/** Grid Cut's arithmetic (`webview/grid.js`, the page's too). */
const Grid = require('./webview/grid.js')

/**
 * Cells written into a folder beside the picture `uri` (`<name>_cells`),
 * each `<name>_<row>_<column>` in `format` (through the server's
 * conversion); a folder with files in it asked about first, unless
 * `overwrite`. How many were written, or null when not.
 * @param {import('vscode').Uri} uri
 * @param {string} format
 * @param {{row: number, col: number, width: number, height: number, rgba: Uint8Array}[]} cells
 * @param {boolean} overwrite
 */
let writeCells = async (uri, format, cells, overwrite) => null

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
 * @param {(name: string, settings: string, data: Uint8Array) => Promise<any>} deps.icons  the server's icons of a picture
 * @param {{previewer: (uri: import('vscode').Uri) => any}} deps.rmbg  Remove Background (`rmbg.js`)
 * @param {string} deps.mapScheme  maps opened as folders
 * @param {(file: string) => string | null} deps.mapOf  the map a path inside one is in
 */
function registerImages(context, {texture, convert, icons, rmbg, mapScheme, mapOf}) {
    writeCells = async (uri, format, cells, overwrite) => {
        const stem = path.posix.basename(uri.path).replace(/\.[^.]+$/, '')
        const dir = uri.with({path: `${path.posix.dirname(uri.path)}/${stem}_cells`})
        let there = []
        try {
            there = await workspace.fs.readDirectory(dir)
        } catch {}
        if (there.length && !overwrite) {
            const go = await window.showWarningMessage(`${path.posix.basename(dir.path)} has files already.`, {modal: true, detail: 'Cells of the same names are written over; the others kept.'}, 'Write Over')
            if (go !== 'Write Over') return null
        }
        await workspace.fs.createDirectory(dir)
        const rows = Math.max(...cells.map(c => c.row)) + 1
        const cols = Math.max(...cells.map(c => c.col)) + 1
        for (const c of cells) {
            const tga = Buffer.alloc(18 + c.width * c.height * 4)
            tga.set([0, 0, 2], 0)
            tga.writeUInt16LE(c.width, 12)
            tga.writeUInt16LE(c.height, 14)
            tga.set([32, 0x28], 16)
            for (let i = 0; i < c.width * c.height; i++) tga.set([c.rgba[i * 4 + 2], c.rgba[i * 4 + 1], c.rgba[i * 4], c.rgba[i * 4 + 3]], 18 + i * 4)
            await workspace.fs.writeFile(Uri.joinPath(dir, `${Grid.name(stem, c.row, c.col, rows, cols)}.${format}`), await convert('cell.tga', format, 90, 0, tga))
        }
        window.setStatusBarMessage(`WC3: ${cells.length} cells written into ${workspace.asRelativePath(dir)}`, 5000)
        return cells.length
    }

    const media = Uri.joinPath(context.extensionUri, 'webview')

    /** The page, its script and style from `webview/`. */
    const html = webview => {
        const nonce = [...Array(32)].map(() => Math.floor(Math.random() * 36).toString(36)).join('')
        const asset = name => webview.asWebviewUri(Uri.joinPath(media, name))
        const fa = name => webview.asWebviewUri(Uri.joinPath(media, 'fontawesome', name))
        const attr = v => String(v).replace(/&/g, '&amp;').replace(/"/g, '&quot;')
        /** A button of an icon: its name, what it does, its key (`hotkey`: bound by the kit, else only shown). */
        const icon = (id, fa, tip, more = '', key = '', hotkey = '') => `<button id="${id}" class="icon" data-tip="${attr(tip)}"${more ? ` data-more="${attr(more)}"` : ''}${key ? ` data-key="${key}"` : ''}${hotkey ? ` data-hotkey="${hotkey}"` : ''}><i class="fa-solid fa-${fa}"></i></button>`
        return `<!doctype html><html><head><meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; img-src data:; font-src ${webview.cspSource}; style-src ${webview.cspSource} 'unsafe-inline'; script-src 'nonce-${nonce}'">
${kitHead(webview, context.extensionUri, nonce)}
<link rel="stylesheet" href="${fa('fontawesome.min.css')}">
<style>
@font-face { font-family: "Font Awesome 6 Free"; font-style: normal; font-weight: 900; font-display: block; src: url("${fa('fa-solid-900.woff2')}") format("woff2"); }
.fa-solid { font-family: "Font Awesome 6 Free"; font-weight: 900; }
</style>
<link rel="stylesheet" href="${asset('texture.css')}">
</head><body data-zoom="${context.globalState.get(LAST_ZOOM) === 1 ? 1 : 'fit'}">
<div id="loading" class="message"><p>Decoding…</p></div>
<div id="error" class="message" hidden><h2>Can't show this picture</h2><p id="error-text"></p></div>
<div id="viewer" hidden>
  <div class="bar">
    <div class="group" id="mips"><span class="label">Mip</span></div>
    <div class="group" id="channels"><span class="label" id="channels-label">Channels</span></div>
    <div class="group" id="background"><span class="label">Background</span></div>
    <div class="group zoom">
      ${icon('zoom-out', 'magnifying-glass-minus', 'Zoom out', 'Ctrl/Cmd + wheel too', '−')}
      <span id="zoom-value" class="zoom-value"></span>
      ${icon('zoom-in', 'magnifying-glass-plus', 'Zoom in', 'Ctrl/Cmd + wheel too', '+')}
      ${icon('zoom-fit', 'expand', 'Fit the window', '', '0')}
      ${icon('zoom-1', 'maximize', 'Actual size, 1:1', '', '1')}
    </div>
    <div class="spacer"></div>
    <span id="info" class="info"></span>
    <div class="group tools">
      ${icon('edit', 'crop-simple', 'Edit', 'Crop, trim, square, rotate, flip, resize; saved into the file or as another', '', 'E')}
      ${icon('grid-cut', 'table-cells', 'Grid Cut', 'Cut it into cells: on each side an offset and a cell\'s size; the cells shown beside it, saved into a folder', '', 'G')}
      ${icon('remove-background', 'wand-magic-sparkles', 'Remove Background', 'A network finds what is in front: how strict, a hard edge, a sticker\'s outline, seen as you set them; Save writes .nobg.png', '', 'B')}
      ${icon('as-icon', 'icons', 'As Icon', 'Every set\'s icons made from this picture, and its own settings (its .bni)', '', 'I')}
      ${icon('convert', 'file-export', 'Convert…', 'Write it as BLP, PNG, TGA or JPEG beside it', '', 'C')}
      ${icon('save', 'download', 'Save this mip as PNG…', '', '', 'Ctrl+Shift+E')}
    </div>
  </div>
  <div id="cutout" class="cutout" hidden></div>
  <div id="edit-bar" class="cutout" hidden></div>
  <div id="grid-bar" class="cutout" hidden></div>
  <div id="main" class="main">
    <div id="stage" class="stage">
      <div id="frame" class="frame checker"><canvas id="canvas"></canvas><div id="selection" class="selection" hidden></div><svg id="grid" class="grid" hidden></svg><div id="grid-handles" class="grid-handles"></div></div>
      <div id="missing" class="message" hidden><p id="missing-text"></p></div>
    </div>
    <div id="splitter" class="splitter" data-tip="Drag: the cells' width" hidden></div>
    <div id="cells" class="cells" hidden></div>
  </div>
  <div id="icons" class="icons" hidden></div>
  <div class="status">
    <span id="pixel" class="pixel" hidden>
      <span id="pos"></span><span id="swatch" class="swatch"></span><span id="rgba"></span><span id="hex"></span>
    </span>
    <span id="edit-status" class="pixel"></span>
  </div>
</div>
<script nonce="${nonce}" src="${asset('grid.js')}"></script>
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

    /** The open viewers by their file's URI (for the tests): the last
     * icons shown, and the page's messages as if it sent them. */
    const views = new Map()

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
            const view = {preview: null, cut: null, receive: msg => onMessage(msg), show: v => webview.postMessage({type: 'view', view: v}), hover: id => webview.postMessage({type: 'hover', id}), grid: g => webview.postMessage({type: 'gridSet', grid: g})}
            /**
             * Edit's picture saved: into the file in its format (BLP at
             * quality 90 with every mip), or as another file and format
             * (`as`, or a format this doesn't write).
             */
            const saveEdited = async ({as, width, height, rgba}) => {
                const ext = path.posix.extname(uri.path).slice(1).toLowerCase()
                const writable = ['blp', 'png', 'tga', 'jpg', 'jpeg']
                let target = uri
                if (as || !writable.includes(ext)) {
                    const picked = await window.showSaveDialog({
                        defaultUri: uri.with({path: uri.path.replace(/\.[^./]+$/, writable.includes(ext) ? `.${ext}` : '.png')}),
                        filters: {'BLP texture': ['blp'], 'PNG image': ['png'], 'TGA image': ['tga'], 'JPEG image': ['jpg', 'jpeg']},
                        title: writable.includes(ext) ? 'Save as' : `Save as (a .${ext} isn't written here)`,
                    })
                    if (!picked) return
                    target = picked
                }
                const to = path.posix.extname(target.path).slice(1).toLowerCase().replace('jpeg', 'jpg')
                if (!['blp', 'png', 'tga', 'jpg'].includes(to)) throw new Error(`can't write a .${to}: BLP, PNG, TGA or JPEG`)
                // As a TGA (top row first) for the server to write as the target.
                const tga = Buffer.alloc(18 + width * height * 4)
                tga.set([0, 0, 2], 0)
                tga.writeUInt16LE(width, 12)
                tga.writeUInt16LE(height, 14)
                tga.set([32, 0x28], 16)
                for (let i = 0; i < width * height; i++) tga.set([rgba[i * 4 + 2], rgba[i * 4 + 1], rgba[i * 4], rgba[i * 4 + 3]], 18 + i * 4)
                await workspace.fs.writeFile(target, await convert('edited.tga', to, 90, 0, tga))
                window.setStatusBarMessage(`WC3: ${workspace.asRelativePath(target)} written`, 4000)
                if (target.toString() !== uri.toString()) await commands.executeCommand('vscode.open', target)
            }
            /**
             * Grid Cut's cells written into a folder beside the picture
             * (`<name>_cells`), each `<name>_<row>_<column>` in the format
             * asked; a folder with files in it asked about first.
             */
            const saveCells = async ({format, cells, grid}) => {
                if (!cells?.length) return
                if (grid) await context.globalState.update(LAST_GRID, grid)
                const n = await writeCells(uri, format, cells, cellsOverwrite)
                if (n === null) return
                view.cellsWritten = n
            }
            /** For the tests: no asking before writing over. */
            let cellsOverwrite = false
            view.overwriteCells = () => (cellsOverwrite = true)
            /** Remove Background's `wc3 rmbg` and the picture's mask, while it's shown. */
            let cutter = null
            const cutout = async cut => {
                cutter ??= rmbg.previewer(uri)
                try {
                    const r = await cutter.preview(cut)
                    if (!r) return
                    view.cut = {width: r.width, height: r.height, ms: r.ms, title: r.title}
                    webview.postMessage({type: 'cutout', width: r.width, height: r.height, ms: r.ms, title: r.title, rgba: new Uint8Array(r.data.buffer, r.data.byteOffset, r.data.byteLength)})
                } catch (e) {
                    view.cut = {error: e instanceof Error ? e.message : String(e)}
                    webview.postMessage({type: 'cutout', error: view.cut.error})
                }
            }
            views.set(uri.toString(), view)

            const settingsUri = uri.with({path: uri.path.replace(/\.[^./]+$/, '.bni')})
            /** The `.bni`'s text as edited: its open editor's, else the disk's, else none. */
            const settingsText = async () => {
                const open = workspace.textDocuments.find(d => d.uri.toString() === settingsUri.toString())
                if (open) return open.getText()
                try {
                    return Buffer.from(await workspace.fs.readFile(settingsUri)).toString('utf8')
                } catch {
                    return ''
                }
            }
            const preview = async () => {
                try {
                    const data = await workspace.fs.readFile(uri)
                    view.preview = await icons(uri.fsPath, await settingsText(), data)
                    webview.postMessage({type: 'icons', preview: view.preview})
                } catch (e) {
                    webview.postMessage({type: 'icons', preview: {error: e instanceof Error ? e.message : String(e)}})
                }
            }
            /** A line of the `.bni`'s `[icon]` (see the header). */
            const setSetting = async (key, value) => {
                const before = await settingsText()
                const after = withSetting(before, key, value)
                if (after === before) return
                const open = workspace.textDocuments.find(d => d.uri.toString() === settingsUri.toString())
                if (open) {
                    const edit = new WorkspaceEdit()
                    edit.replace(settingsUri, new Range(0, 0, open.lineCount, 0), after)
                    await workspace.applyEdit(edit)
                } else {
                    await workspace.fs.writeFile(settingsUri, Buffer.from(after, 'utf8'))
                }
                await preview()
            }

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
            const settingsWatcher = workspace.createFileSystemWatcher(new RelativePattern(dir, path.posix.basename(settingsUri.path)))
            const subscriptions = [
                watcher,
                settingsWatcher,
                watcher.onDidChange(load),
                watcher.onDidCreate(load),
                settingsWatcher.onDidChange(preview),
                settingsWatcher.onDidCreate(preview),
                settingsWatcher.onDidDelete(preview),
                workspace.onDidChangeTextDocument(e => e.document.uri.toString() === settingsUri.toString() && preview()),
                webview.onDidReceiveMessage(msg => onMessage(msg)),
            ]
            /** The page's message; what it starts, to wait on. */
            function onMessage(msg) {
                if (msg.type === 'ready') return load()
                if (msg.type === 'zoomMode') return context.globalState.update(LAST_ZOOM, msg.zoom === 1 ? 1 : 'fit')
                if (msg.type === 'save') return saveMip(uri, msg.mip, msg.png).catch(fail)
                if (msg.type === 'convert') return commands.executeCommand('wc3.image.convert', uri).then(undefined, fail)
                if (msg.type === 'editSave') return saveEdited(msg).catch(fail)
                if (msg.type === 'gridSave') return saveCells(msg).catch(fail)
                if (msg.type === 'cutoutSetup') {
                    cutter ??= rmbg.previewer(uri)
                    return webview.postMessage({type: 'cutoutSetup', models: cutter.models(), settings: cutter.settings()})
                }
                if (msg.type === 'cutout') return cutout(msg.cut)
                if (msg.type === 'cutoutNetworks') {
                    // The catalog: downloaded, updated, deleted, picked; then the page's list again.
                    return commands.executeCommand('wc3.rmbg.models').then(() => {
                        cutter ??= rmbg.previewer(uri)
                        webview.postMessage({type: 'cutoutSetup', models: cutter.models(), settings: {...cutter.settings(), ...(msg.cut ?? {})}})
                    }, fail)
                }
                if (msg.type === 'cutoutSave') return (cutter ??= rmbg.previewer(uri)).save(msg.cut).catch(fail)
                if (msg.type === 'cutoutLeave') {
                    cutter?.dispose()
                    cutter = null
                    return undefined
                }
                if (msg.type === 'icons') return preview()
                if (msg.type === 'iconSetting') return setSetting(msg.key, msg.value).catch(fail)
                return undefined
            }
            panel.onDidDispose(() => {
                cutter?.dispose()
                views.delete(uri.toString())
                subscriptions.forEach(d => d.dispose())
            })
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

    /**
     * Grid Cut in the Explorer: each sheet among the pictures and folders
     * picked cut into cells, written beside it as the viewer's Grid Cut
     * writes them; the grid each one's own guess, the last one the viewer
     * saved with, or one typed. `given` instead of asking: the tests
     * (`grid`: 'guess' or {ox, cw, oy, ch}; `format`; `skip`).
     * @returns {Promise<{written: number, sheets: string[], failed: string[]} | undefined>}
     */
    const gridCutImages = async (uri, uris, given = {}) => {
        const chosen = uris?.length ? uris : uri ? [uri] : []
        // Not the cells cut before.
        const files = (await pictures(chosen)).filter(f => !/_cells\//.test(f.path))
        if (!files.length) {
            window.showInformationMessage('WC3: pick sheets of pictures, or folders of them, to cut into cells.')
            return undefined
        }
        let grid = given.grid
        if (!grid) {
            const last = context.globalState.get(LAST_GRID)
            const picked = await window.showQuickPick([
                {label: '$(wand) Guess Each One\'s', detail: 'The background the corner\'s; the cells where what\'s drawn is, evenly', grid: 'guess'},
                ...(last ? [{label: `$(history) The Last One: ${last.cw}×${last.ch} from ${last.ox}, ${last.oy}`, detail: 'The grid the image viewer\'s Grid Cut last saved with', grid: last}] : []),
                {label: '$(edit) Type One…', detail: 'X offset, cell width, Y offset, cell height', grid: 'type'},
            ], {title: `Cut ${files.length === 1 ? path.posix.basename(files[0].path) : `${files.length} sheets`} into cells`})
            if (!picked) return undefined
            grid = picked.grid
            if (grid === 'type') {
                const typed = await window.showInputBox({title: 'The grid', prompt: 'X offset, cell width, Y offset, cell height (pixels)', value: last ? `${last.ox}, ${last.cw}, ${last.oy}, ${last.ch}` : '0, 64, 0, 64', validateInput: v => /^\s*\d+\s*,\s*[1-9]\d*\s*,\s*\d+\s*,\s*[1-9]\d*\s*$/.test(v) ? null : 'Four numbers: 0, 64, 0, 64'})
                if (!typed) return undefined
                const [ox, cw, oy, ch] = typed.split(',').map(v => +v.trim())
                grid = {ox, cw, oy, ch}
            }
        }
        const format = given.format ?? (await window.showQuickPick(['png', 'blp', 'tga'].map(f => ({label: f.toUpperCase(), format: f})), {title: 'The cells\' format'}))?.format
        if (!format) return undefined
        const skip = given.skip ?? true
        const result = {written: 0, sheets: [], failed: []}
        await window.withProgress({location: ProgressLocation.Notification, title: 'Cutting into cells', cancellable: true}, async (progress, token) => {
            for (const [i, file] of files.entries()) {
                if (token.isCancellationRequested) break
                progress.report({message: `${i + 1}/${files.length} ${path.posix.basename(file.path)}`, increment: 100 / files.length})
                try {
                    const t = await texture(file.fsPath, await workspace.fs.readFile(file))
                    const mip = t.mips?.find(m => m.rgba?.length)
                    if (t.error || !mip) throw new Error(t.error || 'no picture in it')
                    const p = {width: mip.width, height: mip.height, rgba: mip.rgba}
                    const g = grid === 'guess' ? Grid.guess(p) : grid
                    const cells = Grid.cells(p, g).filter(c => !(skip && c.empty)).map(c => ({row: c.row, col: c.col, width: g.cw, height: g.ch, rgba: Grid.pixels(p, c.x, c.y, g.cw, g.ch)}))
                    if (!cells.length) throw new Error(`no cells of ${g.cw}×${g.ch} from ${g.ox}, ${g.oy}`)
                    const n = await writeCells(file, format, cells, !!given.overwrite)
                    if (n === null) continue
                    result.written += n
                    result.sheets.push(file.fsPath)
                } catch (e) {
                    result.failed.push(`${workspace.asRelativePath(file)}: ${e instanceof Error ? e.message : e}`)
                }
            }
        })
        const said = `${result.written} cells of ${result.sheets.length} sheet${result.sheets.length === 1 ? '' : 's'}`
        if (result.failed.length) window.showWarningMessage(`WC3: ${said}, ${result.failed.length} failed: ${result.failed.slice(0, 3).join('; ')}`)
        else window.setStatusBarMessage(`WC3: ${said}`, 5000)
        return result
    }

    context.subscriptions.push(
        commands.registerCommand('wc3.image.gridCut', (uri, uris, given) => gridCutImages(uri, uris, given ?? {}).catch(e => {
            window.showErrorMessage(`WC3: ${e.message}`)
            return undefined
        })),
        window.registerCustomEditorProvider('wc3.image', editor, {supportsMultipleEditorsPerDocument: true}),
        commands.registerCommand('wc3.image.convert', convertImages),
    )
    return views
}

module.exports = {registerImages, withSetting, PICTURE}
