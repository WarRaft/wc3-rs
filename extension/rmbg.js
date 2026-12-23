'use strict'

/**
 * Background removal (`wc3 rmbg`, `rmbg-rs`), on the user's machine with
 * networks the user picks, downloads and updates: nothing of it is in the
 * extension but the list of what there is (`rmbg-models.json`).
 *
 * - **ONNX Runtime**: the official build for this system, PyPI's
 *   `onnxruntime` wheel, its library taken out (`onnxruntime/capi/`),
 *   downloaded with the first network, its SHA-256 checked.
 * - **Networks** (U2-Net, IS-Net, BiRefNet, BEN2 …): each downloaded when
 *   it's first used or asked for in Background Removal Models…, its hash
 *   checked (rembg's MD5s, Hugging Face's SHA-256); one the list now gives
 *   another hash is offered again as an update. The user's own `.onnx`
 *   files are networks too (`wc3.rmbg.customModels`).
 *
 * Both are kept in the extension's global storage (`rmbg/runtime`,
 * `rmbg/models`, with `installed.json` saying which file is which hash),
 * shared with the MCP server (`WC3_RMBG_HOME`; `catalog.json` the list
 * with the user's own networks): its `image_rmbg`, `rmbg_models`,
 * `rmbg_download` use and fill the same.
 *
 * The image viewer's Remove Background shows the picture cut as it's
 * set — the network, how strict its mask (`threshold`, a hard edge), a
 * sticker's outline (width, feather, colour, the canvas made bigger) —
 * again as soon as a setting changes: the network runs once, its mask
 * kept by the viewer's own `wc3 rmbg` (`previewer`). Save writes
 * `<name>.nobg.png` and makes those settings `wc3.rmbg.*`, which Remove
 * Background in the Explorer (any pictures and folders) cuts with: each
 * picture beside itself as `<name>.nobg.png`, one `wc3 rmbg` process a
 * run, the network opened once; cancelling the run kills it.
 */

const fs = require('fs')
const path = require('path')
const crypto = require('crypto')
const zlib = require('zlib')
const https = require('https')
const {spawn} = require('child_process')
const {window, workspace, commands, Uri, ProgressLocation, FileType} = require('vscode')

const CATALOG = require('./rmbg-models.json')
const {withExtension, pathOf} = require('./uris')

/**
 * This system's key in the catalog's runtimes: the one our binary loads. On
 * Windows on ARM it's the x64 one, which Windows runs, and so is its runtime.
 */
const PLATFORM = process.platform === 'win32' ? 'win32-x64' : `${process.platform}-${process.arch}`

/** Every picture Remove Background reads. */
const PICTURE = /\.(blp|dds|tga|png|jpe?g|gif|webp|bmp|tiff?|ico|psd)$/i

const mb = n => `${(n / 1048576).toFixed(n < 10485760 ? 1 : 0)} MB`

/**
 * Downloads `url` into `file` (through a `.part` beside it), following
 * redirects, its `hash` (`md5:…` / `sha256:…`) checked; `report` gets the
 * bytes so far and the total, `token` stops it.
 */
function download(url, file, hash, report, token) {
    const [algo, want] = hash.split(':')
    return new Promise((resolve, reject) => {
        const part = `${file}.part`
        fs.mkdirSync(path.dirname(file), {recursive: true})
        const get = (at, hops) => {
            const req = https.get(at, {headers: {'User-Agent': 'wc3-vscode'}}, res => {
                if (res.statusCode >= 300 && res.statusCode < 400 && res.headers.location && hops < 10) {
                    res.resume()
                    get(new URL(res.headers.location, at).toString(), hops + 1)
                    return
                }
                if (res.statusCode !== 200) {
                    res.resume()
                    reject(new Error(`${url}: HTTP ${res.statusCode}`))
                    return
                }
                const total = +res.headers['content-length'] || 0
                const sum = crypto.createHash(algo)
                const out = fs.createWriteStream(part)
                let got = 0
                token?.onCancellationRequested(() => {
                    req.destroy(new Error('cancelled'))
                    out.destroy()
                })
                res.on('data', chunk => {
                    got += chunk.length
                    sum.update(chunk)
                    report?.(got, total)
                })
                res.pipe(out)
                out.on('finish', () => {
                    const have = sum.digest('hex')
                    if (have !== want) {
                        fs.rmSync(part, {force: true})
                        reject(new Error(`${path.basename(file)}: its ${algo} is ${have}, not ${want}: not kept`))
                        return
                    }
                    fs.renameSync(part, file)
                    resolve(file)
                })
                res.on('error', e => {
                    fs.rmSync(part, {force: true})
                    reject(e)
                })
            })
            req.on('error', e => {
                fs.rmSync(part, {force: true})
                reject(e)
            })
        }
        get(url, 0)
    })
}

/**
 * The entry of the zip `buffer` whose name `wanted` matches, unpacked
 * (stored or deflated): by the central directory.
 * @param {Buffer} buffer
 * @param {RegExp} wanted
 * @returns {{name: string, data: Buffer} | null}
 */
function unzipOne(buffer, wanted) {
    let end = buffer.length - 22
    while (end >= 0 && buffer.readUInt32LE(end) !== 0x06054b50) end--
    if (end < 0) throw new Error('not a zip')
    const count = buffer.readUInt16LE(end + 10)
    let at = buffer.readUInt32LE(end + 16)
    for (let i = 0; i < count; i++) {
        if (buffer.readUInt32LE(at) !== 0x02014b50) throw new Error('a damaged zip')
        const method = buffer.readUInt16LE(at + 10)
        const packed = buffer.readUInt32LE(at + 20)
        const nameLen = buffer.readUInt16LE(at + 28)
        const extraLen = buffer.readUInt16LE(at + 30)
        const commentLen = buffer.readUInt16LE(at + 32)
        const local = buffer.readUInt32LE(at + 42)
        const name = buffer.toString('utf8', at + 46, at + 46 + nameLen)
        at += 46 + nameLen + extraLen + commentLen
        if (!wanted.test(name)) continue
        const start = local + 30 + buffer.readUInt16LE(local + 26) + buffer.readUInt16LE(local + 28)
        const body = buffer.subarray(start, start + packed)
        if (method === 0) return {name, data: Buffer.from(body)}
        if (method === 8) return {name, data: zlib.inflateRawSync(body)}
        throw new Error(`${name}: packed by method ${method}`)
    }
    return null
}

/** ONNX Runtime's library in a wheel (not the Python module's). */
const RUNTIME_LIBRARY = /^onnxruntime\/capi\/(lib)?onnxruntime(\.[\d.]+)?\.(dylib|dll|so(\.[\d.]+)?)$/

/**
 * @param {import('vscode').ExtensionContext} context
 * @param {() => string | null} binary  the `wc3` binary
 */
function registerBackgroundRemoval(context, binary) {
    const home = path.join(pathOf(context.globalStorageUri), 'rmbg')
    const installedFile = path.join(home, 'installed.json')
    /** What's downloaded: file name → hash. */
    const installed = () => {
        try {
            return JSON.parse(fs.readFileSync(installedFile, 'utf8'))
        } catch {
            return {}
        }
    }
    const note = (file, hash) => {
        const now = installed()
        if (hash) now[file] = hash
        else delete now[file]
        fs.mkdirSync(home, {recursive: true})
        fs.writeFileSync(installedFile, JSON.stringify(now, null, 1))
    }
    const settings = () => workspace.getConfiguration('wc3.rmbg')

    /** The networks: the catalog's, then the user's own. */
    const models = () => {
        const own = (settings().get('customModels') ?? []).map(m => ({...m, own: true}))
        return [...CATALOG.models, ...own]
    }
    const modelFile = m => m.own ? m.file : path.join(home, 'models', `${m.id}.onnx`)
    /** `ready`, `update` (another hash in the list now), `missing`. */
    const modelState = m => {
        if (m.own) return fs.existsSync(m.file) ? 'ready' : 'missing'
        const file = modelFile(m)
        if (!fs.existsSync(file)) return 'missing'
        return installed()[path.relative(home, file)] === m.hash ? 'ready' : 'update'
    }

    const runtimeEntry = () => CATALOG.runtime[PLATFORM]
    const runtimeDir = () => path.join(home, 'runtime', runtimeEntry().version)
    /** The runtime's library, when it's there and the one the list names. */
    const runtimeLibrary = () => {
        const entry = runtimeEntry()
        if (!entry) return null
        const dir = runtimeDir()
        const name = fs.existsSync(dir) && fs.readdirSync(dir).find(n => RUNTIME_LIBRARY.test(`onnxruntime/capi/${n}`))
        if (!name) return null
        return installed()[path.relative(home, path.join(dir, name))] === entry.hash ? path.join(dir, name) : null
    }

    const withDownload = (title, fn) => window.withProgress({location: ProgressLocation.Notification, title, cancellable: true}, async (progress, token) => {
        let last = 0
        return fn((got, total) => {
            const pct = total ? Math.floor(got * 100 / total) : 0
            if (pct !== last) progress.report({increment: pct - last, message: `${mb(got)}${total ? ` of ${mb(total)}` : ''}`})
            last = pct
        }, token)
    })

    /** ONNX Runtime downloaded (see the header), its library's path. */
    const ensureRuntime = async () => {
        const have = runtimeLibrary()
        if (have) return have
        const entry = runtimeEntry()
        if (!entry) throw new Error(`there's no ONNX Runtime for ${PLATFORM}`)
        return withDownload(`WC3: ONNX Runtime ${entry.version} (${mb(entry.size)}, once)`, async (report, token) => {
            const wheel = path.join(home, 'runtime', `onnxruntime-${entry.version}.whl`)
            await download(entry.url, wheel, entry.hash, report, token)
            const lib = unzipOne(fs.readFileSync(wheel), RUNTIME_LIBRARY)
            fs.rmSync(wheel, {force: true})
            if (!lib) throw new Error('the wheel has no ONNX Runtime library')
            const dir = runtimeDir()
            fs.rmSync(dir, {recursive: true, force: true})
            fs.mkdirSync(dir, {recursive: true})
            const file = path.join(dir, path.basename(lib.name))
            fs.writeFileSync(file, lib.data, {mode: 0o755})
            note(path.relative(home, file), entry.hash)
            return file
        })
    }

    /** `m` downloaded (or again, for an update), its file. */
    const ensureModel = async (m, again = false) => {
        if (m.own) {
            if (!fs.existsSync(m.file)) throw new Error(`${m.title ?? m.id}: no ${m.file}`)
            return m.file
        }
        const file = modelFile(m)
        if (!again && modelState(m) === 'ready') return file
        await withDownload(`WC3: ${m.title} (${mb(m.size)})`, (report, token) => download(m.url, file, m.hash, report, token))
        note(path.relative(home, file), m.hash)
        return file
    }

    const label = m => {
        const state = modelState(m)
        const mark = state === 'ready' ? '$(check) ' : state === 'update' ? '$(arrow-up) ' : '$(cloud-download) '
        return {
            label: `${mark}${m.title ?? m.id}`,
            description: m.own ? m.file : `${mb(m.size)}${state === 'update' ? ', an update' : state === 'missing' ? ', not downloaded' : ''}`,
            detail: m.about,
            model: m,
        }
    }

    /** Asks for a network: the installed ones first. */
    const pickModel = async title => {
        const order = {ready: 0, update: 1, missing: 2}
        const items = models().map(label).sort((a, b) => order[modelState(a.model)] - order[modelState(b.model)])
        return (await window.showQuickPick(items, {title, placeHolder: 'A network not downloaded is downloaded'}))?.model
    }

    /** Background Removal Models…: download, update, delete, make the one used. */
    const manage = async () => {
        const m = await pickModel('Background removal networks')
        if (!m) return
        const state = modelState(m)
        const actions = [
            ...(state === 'missing' ? ['Download'] : []),
            ...(state === 'update' ? ['Update'] : []),
            ...(state !== 'missing' && !m.own ? ['Download Again', 'Delete'] : []),
            'Use It',
        ]
        const action = await window.showQuickPick(actions, {title: m.title ?? m.id})
        if (!action) return
        if (action === 'Delete') {
            fs.rmSync(modelFile(m), {force: true})
            note(path.relative(home, modelFile(m)), null)
        } else if (action === 'Use It') {
            await settings().update('model', m.id, true)
        } else {
            await ensureModel(m, action !== 'Download')
        }
    }

    /** The pictures in `uris`: files as they are, folders' at any depth. */
    const pictures = async uris => {
        const out = []
        const walk = async uri => {
            const stat = await workspace.fs.stat(uri)
            if (stat.type & FileType.Directory) {
                for (const [name] of await workspace.fs.readDirectory(uri)) await walk(Uri.joinPath(uri, name))
            } else if (PICTURE.test(uri.path) && !/\.nobg\.png$/i.test(uri.path)) out.push(uri)
        }
        for (const uri of uris) await walk(uri)
        return out
    }

    /** One `wc3 rmbg` process: requests in turn (see `cli/src/rmbg.rs`). */
    const worker = () => {
        const exe = binary()
        if (!exe) throw new Error('no wc3 binary for this system')
        const child = spawn(exe, ['rmbg'], {stdio: ['pipe', 'pipe', 'pipe']})
        let buffer = Buffer.alloc(0)
        let waiting = null
        let failed = null
        let stderr = ''
        const take = () => {
            if (!waiting) return
            if (buffer.length < 4) return
            const headLen = buffer.readUInt32LE(0)
            if (buffer.length < 8 + headLen) return
            const dataLen = buffer.readUInt32LE(4 + headLen)
            if (buffer.length < 8 + headLen + dataLen) return
            const head = JSON.parse(buffer.toString('utf8', 4, 4 + headLen))
            const data = buffer.subarray(8 + headLen, 8 + headLen + dataLen)
            buffer = buffer.subarray(8 + headLen + dataLen)
            const w = waiting
            waiting = null
            w.resolve({head, data})
        }
        child.stdout.on('data', chunk => {
            buffer = Buffer.concat([buffer, chunk])
            take()
        })
        child.stderr.on('data', chunk => stderr += chunk)
        child.on('exit', (code, signal) => {
            failed = new Error(signal ? 'stopped' : `wc3 rmbg ended (${code})${stderr ? `: ${stderr.trim().split('\n').pop()}` : ''}`)
            waiting?.reject(failed)
            waiting = null
        })
        child.on('error', e => {
            failed = e
            waiting?.reject(e)
        })
        const frame = b => {
            const len = Buffer.alloc(4)
            len.writeUInt32LE(b.length)
            child.stdin.write(len)
            child.stdin.write(b)
        }
        return {
            ask(request, bytes) {
                if (failed) return Promise.reject(failed)
                return new Promise((resolve, reject) => {
                    waiting = {resolve, reject}
                    frame(Buffer.from(JSON.stringify(request)))
                    frame(Buffer.from(bytes))
                })
            },
            kill: () => child.kill(),
            end: () => child.stdin.end(),
        }
    }

    /** How Remove Background cuts: the settings (`wc3.rmbg.*`). */
    const cutSettings = () => {
        const c = settings()
        return {
            model: c.get('model') || '',
            threshold: c.get('threshold') ?? 0,
            binary: c.get('binary') ?? false,
            sticker: c.get('sticker') ?? false,
            stickerWidth: c.get('stickerWidth') ?? 6,
            stickerFeather: c.get('stickerFeather') ?? 1.5,
            stickerColor: c.get('stickerColor') || '#ffffff',
            stickerPad: c.get('stickerPad') ?? true,
        }
    }
    /** `cut` (as `cutSettings`) made the settings (the Explorer's too). */
    const keepSettings = async cut => {
        const c = settings()
        for (const [k, v] of Object.entries(cut)) if (c.get(k) !== v) await c.update(k, v, true)
    }
    /** A request's cutting part. */
    const cutRequest = cut => ({
        threshold: cut.threshold,
        binary: cut.binary,
        ...(cut.sticker ? {sticker: {width: cut.stickerWidth, feather: cut.stickerFeather, pad: cut.stickerPad, color: [1, 3, 5].map(i => parseInt(cut.stickerColor.slice(i, i + 2), 16) || 0)}} : {}),
    })
    /** A network by its id, its runtime and file downloaded when they aren't. */
    const ready = async id => {
        const m = models().find(x => x.id === id)
        if (!m) throw new Error(`no network '${id}'`)
        const pre = CATALOG.preprocess[m.preprocess]
        if (!pre) throw new Error(`${m.title ?? m.id}: no preprocess '${m.preprocess}' (${Object.keys(CATALOG.preprocess).join(', ')})`)
        return {m, pre, runtime: await ensureRuntime(), model: await ensureModel(m)}
    }

    /**
     * The image viewer's Remove Background of `uri`: one `wc3 rmbg` while
     * it's open, the picture's mask kept in it, so cutting again
     * (`preview`) runs no network; `save` writes `<name>.nobg.png` and
     * makes the settings Remove Background's.
     * @param {import('vscode').Uri} uri
     */
    const previewer = uri => {
        let w = null
        let chain = Promise.resolve()
        /** Newer requests drop the older ones still waiting. */
        let latest = 0
        const key = async () => {
            const stat = await workspace.fs.stat(uri)
            return `${uri.toString()}@${stat.mtime}:${stat.size}`
        }
        const run = async (cut, raw) => {
            const {m, pre, runtime, model} = await ready(cut.model)
            w ??= worker()
            const k = await key()
            const request = {runtime, model, name: pathOf(uri), ...pre, ...cutRequest(cut), key: k, raw}
            // The bytes only when the mask isn't kept: the first time, and
            // after another network or a change to the file.
            let {head, data} = await w.ask(request, new Uint8Array())
            if (head.error) {
                ({head, data} = await w.ask(request, await workspace.fs.readFile(uri)))
            }
            if (head.error) throw new Error(head.error)
            return {...head, data, title: m.title ?? m.id}
        }
        return {
            models: () => models().map(m => ({id: m.id, title: m.title ?? m.id, state: modelState(m), size: m.own ? 0 : m.size, about: m.about ?? ''})),
            settings: cutSettings,
            preview(cut) {
                const mine = ++latest
                const next = chain.then(async () => {
                    if (mine !== latest) return null
                    return run(cut, true)
                })
                chain = next.catch(() => {})
                return next
            },
            async save(cut) {
                const out = withExtension(uri, '.nobg.png')
                try {
                    await workspace.fs.stat(out)
                    const answer = await window.showWarningMessage(`${path.posix.basename(out.path)} already there.`, {modal: true}, 'Overwrite')
                    if (answer !== 'Overwrite') return null
                } catch {}
                const done = chain.then(() => run(cut, false))
                chain = done.catch(() => {})
                const {data} = await done
                await workspace.fs.writeFile(out, data)
                await keepSettings(cut)
                window.setStatusBarMessage(`WC3: ${workspace.asRelativePath(out)} written; Remove Background cuts so from now on`, 5000)
                return out
            },
            dispose() {
                w?.kill()
                w = null
            },
        }
    }

    /**
     * Remove Background (see the header). `given` instead of asking: the
     * network's id, `existing` (`overwrite` / `skip`): the tests.
     * @returns {Promise<{written: string[], skipped: string[], failed: string[]} | undefined>}
     */
    const removeBackground = async (uri, uris, given = {}) => {
        const chosen = uris?.length ? uris : uri ? [uri] : []
        const files = await pictures(chosen)
        if (!files.length) {
            window.showInformationMessage('WC3: pick pictures or folders to remove the background of.')
            return undefined
        }
        let m = models().find(x => x.id === (given.model ?? settings().get('model')))
        if (!m) {
            m = await pickModel('Remove the background with')
            if (!m) return undefined
            await settings().update('model', m.id, true)
        }
        const runtime = await ensureRuntime()
        const model = await ensureModel(m)
        const pre = CATALOG.preprocess[m.preprocess]
        if (!pre) throw new Error(`${m.title ?? m.id}: no preprocess '${m.preprocess}' (${Object.keys(CATALOG.preprocess).join(', ')})`)
        const todo = files.map(from => ({from, to: withExtension(from, '.nobg.png')}))
        const result = {written: [], skipped: [], failed: []}
        let existing = given.existing
        const taken = []
        for (const t of todo) {
            try {
                await workspace.fs.stat(t.to)
                taken.push(t)
            } catch {}
        }
        if (taken.length && !existing) {
            const answer = await window.showWarningMessage(`${taken.length === 1 ? path.posix.basename(taken[0].to.path) : `${taken.length} pictures without their background`} already there.`, {modal: true}, 'Overwrite', 'Skip Them')
            if (!answer) return undefined
            existing = answer === 'Overwrite' ? 'overwrite' : 'skip'
        }
        const w = worker()
        try {
            await window.withProgress({location: ProgressLocation.Notification, title: `Removing the background (${m.title ?? m.id})`, cancellable: true}, async (progress, token) => {
                token.onCancellationRequested(() => w.kill())
                for (const [i, {from, to}] of todo.entries()) {
                    if (token.isCancellationRequested) break
                    progress.report({message: `${i + 1}/${todo.length} ${path.posix.basename(from.path)}`, increment: 100 / todo.length})
                    if (existing === 'skip' && taken.some(t => t.to.toString() === to.toString())) {
                        result.skipped.push(pathOf(from))
                        continue
                    }
                    try {
                        const bytes = await workspace.fs.readFile(from)
                        const request = {runtime, model, name: pathOf(from), ...pre, ...cutRequest(cutSettings())}
                        const {head, data} = await w.ask(request, bytes)
                        if (head.error) throw new Error(head.error)
                        await workspace.fs.writeFile(to, data)
                        result.written.push(pathOf(to))
                    } catch (e) {
                        if (token.isCancellationRequested) break
                        result.failed.push(`${workspace.asRelativePath(from)}: ${e instanceof Error ? e.message : e}`)
                    }
                }
            })
        } finally {
            w.end()
        }
        const said = `${result.written.length} without their background` + (result.skipped.length ? `, ${result.skipped.length} left alone` : '')
        if (result.failed.length) window.showWarningMessage(`WC3: ${said}, ${result.failed.length} failed: ${result.failed.slice(0, 3).join('; ')}`)
        else window.setStatusBarMessage(`WC3: ${said}`, 5000)
        return result
    }

    /** The list with the user's own networks, for the MCP server (`image_rmbg`). */
    const writeCatalog = () => {
        try {
            fs.mkdirSync(home, {recursive: true})
            fs.writeFileSync(path.join(home, 'catalog.json'), JSON.stringify({...CATALOG, models: models().map(({own, ...m}) => m)}, null, 1))
        } catch {}
    }
    writeCatalog()

    const fail = e => window.showErrorMessage(`WC3: ${e instanceof Error ? e.message : e}`)
    context.subscriptions.push(
        workspace.onDidChangeConfiguration(e => e.affectsConfiguration('wc3.rmbg.customModels') && writeCatalog()),
        commands.registerCommand('wc3.rmbg.models', () => manage().catch(fail)),
        commands.registerCommand('wc3.image.removeBackground', (uri, uris, given) => removeBackground(uri, uris, given).catch(e => {
            fail(e)
            return undefined
        })),
    )
    return {home, ensureRuntime, ensureModel, models, previewer}
}

module.exports = {registerBackgroundRemoval, unzipOne, download, RUNTIME_LIBRARY}
