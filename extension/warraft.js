// WarRaft (warraft.org): signing in, and publishing a project's map.
//
// Signing in: the site makes a token for VS Code. The command opens
// `<site>/link?state=…&scheme=<this editor's>`; the user agrees there; the
// site sends the token back to `<scheme>://warraft.wc3/auth?token=…&state=…`,
// kept in the editor's secrets (one per site). It's sent as
// `Authorization: Bearer`; revoked on the site ("Мои файлы").
//
// Publishing (`wc3.publish`): the map built first (the check: a build
// with errors in its script isn't published), its version asked (the
// last one, `[publish] version=` of wc3.bni, a step on), the map
// uploaded with it, and its pictures (`wc3 publish-info`: the preview, a
// map may have none, and the minimap, as WebP), then a post: the
// project's README.md (a post's text, its elements, <title>, <tags> …,
// the site's), with ours first: #map, the file, the pictures, the title
// (the map's name, its header's, or the project's folder's; not when
// the README has its own); the first time the map's own, after that a
// version's, answering the map's (<reply>, `[publish] post=`). The
// version and the post written to wc3.bni.

const {commands, window, workspace, env, Uri, ProgressLocation, WorkspaceEdit, Range} = require('vscode')
const {execFile} = require('child_process')
const crypto = require('crypto')
const os = require('os')
const fs = require('fs')
const http = require('http')
const https = require('https')
const path = require('path')

/** The site: `wc3.warraft.url` (another for trying it locally). */
function site() {
    return (workspace.getConfiguration('wc3').get('warraft.url') || 'https://warraft.org').replace(/\/+$/, '')
}

const secretKey = () => `warraft.token:${site()}`

/**
 * A request to the site: JSON back (an error's text thrown).
 *
 * @param {string} method
 * @param {string} route under /api/
 * @param {{token?: string, json?: unknown, file?: string, headers?: Record<string, string>, progress?: (sent: number, total: number) => void}} [o]
 * @returns {Promise<any>}
 */
function request(method, route, o = {}) {
    const url = new URL(`${site()}/api/${route}`)
    const headers = {...o.headers}
    if (o.token) headers.Authorization = `Bearer ${o.token}`
    let body = null
    if (o.json !== undefined) {
        body = Buffer.from(JSON.stringify(o.json))
        headers['Content-Type'] = 'application/json'
        headers['Content-Length'] = String(body.length)
    }
    let size = 0
    if (o.file) {
        size = fs.statSync(o.file).size
        headers['Content-Type'] = 'application/octet-stream'
        headers['Content-Length'] = String(size)
    }
    return new Promise((resolve, reject) => {
        const req = (url.protocol === 'https:' ? https : http).request(url, {method, headers}, res => {
            let text = ''
            res.setEncoding('utf8')
            res.on('data', d => { text += d })
            res.on('end', () => {
                let v = null
                try {
                    v = JSON.parse(text)
                } catch (_) {
                    // Not JSON (a proxy's page): its status says.
                }
                if (res.statusCode >= 200 && res.statusCode < 300) resolve(v)
                else reject(new Error(v?.error ?? `${res.statusCode} ${res.statusMessage}`))
            })
        })
        req.on('error', reject)
        if (o.file) {
            let sent = 0
            const stream = fs.createReadStream(o.file)
            stream.on('data', d => {
                sent += d.length
                o.progress?.(sent, size)
            })
            stream.on('error', e => req.destroy(e))
            stream.pipe(req)
        } else {
            req.end(body ?? undefined)
        }
    })
}

/** A `[section] key=` of a BNI's text ('' when there's none). */
function bniGet(text, section, key) {
    let inside = false
    for (const raw of text.split(/\r\n|\r|\n/)) {
        const t = raw.replace(/\/\/.*$/, '').trim()
        const s = /^\[([^\]]*)\]/.exec(t)
        if (s) {
            inside = s[1].trim() === section
            continue
        }
        const kv = /^([^=]+)=(.*)$/.exec(t)
        if (inside && kv && kv[1].trim() === key) return kv[2].trim().replace(/^"(.*)"$/, '$1')
    }
    return ''
}

/** The text with `[section] key=value` set (the line replaced, or added
 *  at the section's end, or the section added). */
function bniSet(text, section, key, value) {
    const eol = text.includes('\r\n') ? '\r\n' : '\n'
    const lines = text.split(/\r\n|\r|\n/)
    let start = -1
    let end = lines.length
    for (let i = 0; i < lines.length; i++) {
        const s = /^\s*\[([^\]]*)\]/.exec(lines[i])
        if (!s) continue
        if (start >= 0) {
            end = i
            break
        }
        if (s[1].trim() === section) start = i
    }
    const line = `${key}=${value}`
    if (start < 0) {
        while (lines.length && lines[lines.length - 1].trim() === '') lines.pop()
        return [...lines, '', `[${section}]`, line, ''].join(eol)
    }
    for (let i = start + 1; i < end; i++) {
        const kv = /^\s*([^=\s]+)\s*=/.exec(lines[i])
        if (kv && kv[1] === key) {
            lines[i] = line
            return lines.join(eol)
        }
    }
    let at = end
    while (at > start + 1 && lines[at - 1].trim() === '') at--
    lines.splice(at, 0, line)
    return lines.join(eol)
}

/** The next version: the last number of the last one a step on. */
function nextVersion(last) {
    if (!last) return '1.0'
    const m = /^(.*?)(\d+)(\D*)$/.exec(last)
    return m ? `${m[1]}${Number(m[2]) + 1}${m[3]}` : last
}

/**
 * A map's name and pictures (`wc3 publish-info`), the pictures written
 * to a folder of their own.
 * @param {string} binary
 * @param {string} map
 * @returns {Promise<{name: string, preview: string | null, minimap: string | null, folder: string}>}
 */
function mapInfo(binary, map) {
    const folder = fs.mkdtempSync(path.join(os.tmpdir(), 'wc3-publish-'))
    return new Promise((resolve, reject) => execFile(binary, ['publish-info', map, folder], (e, out, err) => {
        if (e) return reject(new Error(err.trim() || e.message))
        resolve({...JSON.parse(out), folder})
    }))
}

/**
 * @param {import('vscode').ExtensionContext} context
 * @param {(arg: unknown, title: string) => Promise<string | null>} pickManifest
 * @param {() => string | null} binary the `wc3` binary
 */
function registerWarRaft(context, pickManifest, binary) {
    /** The sign-ins asked for, by their state (the answer's must match). */
    const pending = new Map()

    const token = () => context.secrets.get(secretKey())

    const signIn = async () => {
        const state = crypto.randomBytes(24).toString('hex')
        const done = new Promise(resolve => pending.set(state, resolve))
        const q = new URLSearchParams({state, scheme: env.uriScheme})
        await env.openExternal(Uri.parse(`${site()}/link?${q}`))
        // The answer comes by the URI (or never: the user went away).
        const got = await window.withProgress(
            {location: ProgressLocation.Notification, title: 'WC3: signing in to WarRaft in the browser…', cancellable: true},
            (_, cancel) => Promise.race([done, new Promise(resolve => cancel.onCancellationRequested(() => resolve(null)))]),
        )
        pending.delete(state)
        if (!got) return null
        await context.secrets.store(secretKey(), got)
        const me = await request('GET', 'me', {token: got}).catch(() => null)
        window.showInformationMessage(`WC3: signed in to WarRaft${me ? ` as ${me.name}` : ''}.`)
        return got
    }

    /** The token, signing in first if there's none (or it stopped working). */
    const signedIn = async () => {
        let t = await token()
        if (t && await request('GET', 'me', {token: t}).catch(() => null)) return t
        if (t) await context.secrets.delete(secretKey())
        const go = await window.showInformationMessage('WC3: publishing needs signing in to WarRaft (by Discord, in the browser).', 'Sign In')
        if (go !== 'Sign In') return null
        return signIn()
    }

    /** wc3.bni changed: through its document (open or not), saved. */
    const writeManifest = async (manifest, change) => {
        const doc = await workspace.openTextDocument(Uri.file(manifest))
        const text = change(doc.getText())
        const edit = new WorkspaceEdit()
        edit.replace(doc.uri, new Range(doc.positionAt(0), doc.positionAt(doc.getText().length)), text)
        await workspace.applyEdit(edit)
        await doc.save()
    }

    /**
     * `arg`: a file (a menu's), or `{manifest, version}`: given (a
     * script's; the version asked without it).
     */
    const publish = async arg => {
        const given = arg && !(arg instanceof Uri) && typeof arg === 'object' ? arg : {}
        const ask = (key, options) => given[key] !== undefined ? Promise.resolve(given[key]) : window.showInputBox(options)
        const manifest = given.manifest ?? await pickManifest(arg, 'Publish the map of which project?')
        if (!manifest) return window.showWarningMessage('WC3: no wc3.bni in the workspace or above the active file.')
        const root = path.dirname(manifest)
        const t = await signedIn()
        if (!t) return

        // The check: built, without errors.
        const built = await commands.executeCommand('wc3.build', Uri.file(manifest))
        if (!built) return
        if (built.code !== 0) return window.showErrorMessage('WC3: not published: the map has to build without errors first.')
        const map = /^[^:\n]+: (.+?) \(\d+ files/m.exec(built.output)?.[1]
        if (!map || !fs.existsSync(map)) return window.showErrorMessage('WC3: not published: where the build wrote the map is unknown (see the output "WC3 Build").')

        const text = fs.readFileSync(manifest, 'utf8')
        const last = bniGet(text, 'publish', 'version')
        let post = bniGet(text, 'publish', 'post')
        // The map's post deleted on the site: published as new.
        if (post && !await request('GET', `posts/${post}`).catch(() => null)) post = ''

        const version = await ask('version', {
            title: `Publish ${path.basename(map)} to WarRaft: the version`,
            prompt: last ? `The last published: ${last}` : 'The map\'s first version on WarRaft',
            value: nextVersion(last),
            validateInput: v => !v.trim() ? 'A version' : v.trim().length > 32 ? 'Up to 32 characters' : v.trim() === last ? 'Published already' : null,
        })
        if (!version) return
        // The post's text: the project's README.md, if it has one (else
        // none: the map and its version say it); its title the project's.
        const readme = fs.readdirSync(root).find(f => f.toLowerCase() === 'readme.md')
        const body = readme ? fs.readFileSync(path.join(root, readme), 'utf8').trim() : ''
        const exe = binary()
        if (!exe) return
        const info = await mapInfo(exe, map).catch(e => {
            window.showErrorMessage(`WC3: not published: the map's pictures: ${e.message}`)
            return null
        })
        if (!info) return
        const name = info.name || path.basename(root)

        const result = await window.withProgress({location: ProgressLocation.Notification, title: `WC3: publishing ${path.basename(map)} ${version}…`}, async p => {
            let shown = 0
            const file = await request('POST', 'files', {
                token: t,
                file: map,
                headers: {'X-Name': encodeURIComponent(path.basename(map)), 'X-Version': encodeURIComponent(version.trim())},
                progress: (sent, total) => {
                    const now = Math.floor(sent / total * 90)
                    if (now > shown) {
                        p.report({increment: now - shown, message: `${Math.round(sent / total * 100)}%`})
                        shown = now
                    }
                },
            })
            // The pictures (WebP, small): after the map.
            const picture = async at => at && (await request('POST', 'files', {token: t, file: at, headers: {'X-Name': encodeURIComponent(path.basename(at))}})).id
            p.report({message: 'pictures'})
            const pictures = {}
            for (const key of ['preview', 'minimap']) {
                const id = await picture(info[key])
                if (id) pictures[key] = id
            }
            // The post is its text (the site reads its elements): the
            // README's, ours put first; its title the map's unless the
            // README has one (a line's <title>), its tags with #map.
            const own = new RegExp('^<title>', 'm').test(body)
            const head = [
                own ? null : `<title>${post ? `${name} ${version.trim()}` : name}</title>`,
                '<tags>map</tags>',
                post ? `<reply>${post}</reply>` : null,
                `<files>${file.id}</files>`,
                ...Object.entries(pictures).map(([k, id]) => `<${k}>${id}</${k}>`),
            ].filter(Boolean).join('\n')
            const made = await request('POST', 'posts', {token: t, json: {text: body ? `${head}\n\n${body}` : head}})
            return {file, id: made.id}
        }).catch(e => {
            window.showErrorMessage(`WC3: not published: ${e.message}`)
            return null
        }).finally(() => fs.rmSync(info.folder, {recursive: true, force: true}))
        if (!result) return null
        const mapPost = post || result.id
        await writeManifest(manifest, s => bniSet(bniSet(s, 'publish', 'version', version.trim()), 'publish', 'post', mapPost))
        window.showInformationMessage(`WC3: ${path.basename(map)} ${version.trim()} published on WarRaft.`, 'Open').then(go => {
            if (go) env.openExternal(Uri.parse(`${site()}/post/${result.id}`))
        })
        return {post: result.id, mapPost, file: result.file}
    }

    context.subscriptions.push(
        window.registerUriHandler({
            handleUri(uri) {
                if (uri.path !== '/auth') return
                const q = new URLSearchParams(uri.query)
                const resolve = pending.get(q.get('state') ?? '')
                // Only an answer to a sign-in asked for here.
                if (resolve && q.get('token')) resolve(q.get('token'))
            },
        }),
        commands.registerCommand('wc3.warraft.signIn', () => signIn().catch(e => window.showErrorMessage(`WC3: ${e.message}`))),
        commands.registerCommand('wc3.warraft.signOut', async () => {
            await context.secrets.delete(secretKey())
            window.showInformationMessage('WC3: signed out of WarRaft (the token stays on the site till revoked there: "Мои файлы").')
        }),
        commands.registerCommand('wc3.publish', arg => publish(arg).catch(e => window.showErrorMessage(`WC3: ${e.message}`))),
    )
    // For the tests: a token as if signed in (the browser's part skipped).
    return {setToken: t => context.secrets.store(secretKey(), t)}
}

module.exports = {registerWarRaft, bniGet, bniSet, nextVersion}
