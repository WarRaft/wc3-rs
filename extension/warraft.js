// WarRaft (warraft.org): signing in, and publishing a project's map.
//
// Signing in, once: the command opens `<site>/link?state=…&scheme=<this
// editor's>`; the user agrees there; the site sends a token back to
// `<scheme>://warraft.wc3/auth?token=…&state=…`, kept in the editor's
// secrets (one per site) till it's revoked on the site ("Мои файлы"):
// the site keeps it as long. Sent as `Authorization: Bearer`. The status
// bar says who's signed in (a click: sign in, the site, sign out).
//
// Publishing (`wc3.publish`), step by step, each in the output "WC3
// Publish":
//   1. signed in (once: the token kept);
//   2. the project's `[publish]` (its document's text, unsaved too):
//      the last version, the map's post;
//   3. the version: semantic (semver.org), higher than the last (a patch,
//      a minor or a major step on, or another): the site refuses a lower
//      one too; a new version's "what's new": its section of the
//      project's CHANGELOG.md (`## 1.2.0`), else asked, and not needed:
//      empty, the post is the version and its file;
//   4. the map built (the check: a build with errors in its script isn't
//      published);
//   5. its name and pictures (`wc3 publish-info`: the header's name, the
//      preview, a map may have none, and the minimap, as WebP);
//   6. the room: the sizes of what's sent against the site's limits and
//      what the user uses (nothing sent when they won't fit); what the
//      site has already (by SHA-256, asked) takes none;
//   7. what's to be published shown, and asked (the map, its size, the
//      version, the pictures or what's new, the room);
//   8. the files uploaded, the post made. The first time the map's own:
//      the project's README.md (a post's text, its elements the site's:
//      <title>, <tags> …) with ours first: #map, the file, the pictures,
//      the title (the map's name; not when the README has its own).
//      After that a version's, answering it (<reply>): its title (the
//      name and the version), the file, what's new, nothing else;
//   9. `[publish] version=` and `post=` written to wc3.bni by its
//      helpers (manifest-edit.js, the Project Settings page's: the key's
//      line only, the rest of the text as it was), the document saved.

const {commands, window, workspace, env, Uri, ProgressLocation, WorkspaceEdit, Range, StatusBarAlignment} = require('vscode')
const {execFile} = require('child_process')
const crypto = require('crypto')
const fs = require('fs')
const http = require('http')
const https = require('https')
const os = require('os')
const path = require('path')
const zlib = require('zlib')
const edit = require('./manifest-edit')


/** The site: `wc3.warraft.url` (another for trying it locally). */
function site() {
    return (workspace.getConfiguration('wc3').get('warraft.url') || 'https://warraft.org').replace(/\/+$/, '')
}

const secretKey = () => `warraft.token:${site()}`

/**
 * A request to the site: JSON back (an error's text thrown). Asked
 * uncompressed, read compressed too (VS Code's own https, through its
 * proxy support, may ask for it); what isn't JSON is an error, its start
 * shown.
 *
 * @param {string} method
 * @param {string} route under /api/
 * @param {{token?: string, json?: unknown, file?: string, headers?: Record<string, string>, progress?: (sent: number, total: number) => void}} [o]
 * @returns {Promise<any>}
 */
function request(method, route, o = {}) {
    const url = new URL(`${site()}/api/${route}`)
    const headers = {'Accept-Encoding': 'identity', Accept: 'application/json', ...o.headers}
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
            const chunks = []
            res.on('data', d => chunks.push(d))
            res.on('end', () => {
                let text
                try {
                    const raw = Buffer.concat(chunks)
                    const enc = (res.headers['content-encoding'] ?? '').toLowerCase()
                    text = (enc === 'gzip' ? zlib.gunzipSync(raw) : enc === 'br' ? zlib.brotliDecompressSync(raw) : enc === 'deflate' ? zlib.inflateSync(raw) : raw).toString('utf8')
                } catch (e) {
                    return reject(new Error(`${method} /api/${route}: ${res.statusCode}, a body not read (${e.message})`))
                }
                let v
                try {
                    v = JSON.parse(text)
                } catch (_) {
                    const start = text.replace(/\s+/g, ' ').trim().slice(0, 120)
                    return reject(new Error(`${method} /api/${route}: ${res.statusCode} ${res.statusMessage ?? ''}, not JSON${start ? `: "${start}"` : ' (empty)'}`))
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

// Semantic versions (semver.org): MAJOR.MINOR.PATCH, a pre-release
// (-beta.1), build metadata (+…, not compared).
const SEMVER = /^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)(?:-((?:0|[1-9]\d*|\d*[a-zA-Z-][0-9a-zA-Z-]*)(?:\.(?:0|[1-9]\d*|\d*[a-zA-Z-][0-9a-zA-Z-]*))*))?(?:\+([0-9a-zA-Z-]+(?:\.[0-9a-zA-Z-]+)*))?$/

/** A version's parts, or null when it isn't one. */
function semver(v) {
    const m = SEMVER.exec(v ?? '')
    return m && {major: +m[1], minor: +m[2], patch: +m[3], pre: m[4] ? m[4].split('.') : []}
}

/** <0, 0, >0 as `a` is lower than, as, higher than `b` (semver's order). */
function compareVersions(a, b) {
    const x = semver(a)
    const y = semver(b)
    for (const k of ['major', 'minor', 'patch']) if (x[k] !== y[k]) return x[k] - y[k]
    // A pre-release is lower than its release.
    if (!x.pre.length || !y.pre.length) return y.pre.length - x.pre.length
    for (let i = 0; i < Math.max(x.pre.length, y.pre.length); i++) {
        const [p, q] = [x.pre[i], y.pre[i]]
        if (p === undefined) return -1
        if (q === undefined) return 1
        const [pn, qn] = [/^\d+$/.test(p), /^\d+$/.test(q)]
        if (pn && qn && +p !== +q) return +p - +q
        if (pn !== qn) return pn ? -1 : 1
        if (p !== q) return p < q ? -1 : 1
    }
    return 0
}

/** The steps on from `last` (none: 1.0.0): patch, minor, major. */
function nextVersions(last) {
    const v = semver(last)
    if (!v) return {patch: '1.0.0', minor: '1.0.0', major: '1.0.0'}
    // A pre-release's patch step is its release.
    const patch = v.pre.length ? `${v.major}.${v.minor}.${v.patch}` : `${v.major}.${v.minor}.${v.patch + 1}`
    return {patch, minor: `${v.major}.${v.minor + 1}.0`, major: `${v.major + 1}.0.0`}
}

/** Why `v` can't be published after `last` (null: it can). */
function versionProblem(v, last) {
    if (!semver(v)) return 'A semantic version: 1.2.0, 1.3.0-beta.1 (semver.org)'
    if (v.length > 32) return 'Up to 32 characters'
    if (last && semver(last) && compareVersions(v, last) <= 0) return `Higher than the last published, ${last}`
    return null
}

/**
 * A version's section of the project's CHANGELOG.md (`## 1.2.0`, `##
 * [1.2.0] - 2026-12-03`, `## v1.2.0`): its text to the next heading of
 * its level or above; null when there's none.
 */
function changelog(root, version) {
    const name = fs.readdirSync(root).find(f => f.toLowerCase() === 'changelog.md')
    if (!name) return null
    const lines = fs.readFileSync(path.join(root, name), 'utf8').split(/\r?\n/)
    const esc = version.replace(/[.+]/g, '\\$&')
    const head = new RegExp(`^(#{1,6})\\s*\\[?v?${esc}\\]?(\\s|$)`)
    const at = lines.findIndex(l => head.test(l))
    if (at < 0) return null
    const level = head.exec(lines[at])[1].length
    const end = lines.findIndex((l, i) => i > at && /^(#{1,6})\s/.test(l) && /^#+/.exec(l)[0].length <= level)
    const text = lines.slice(at + 1, end < 0 ? undefined : end).join('\n').trim()
    return text || null
}

/** The `wc3` binary run: its stdout (its stderr the error). */
function run(binary, args) {
    return new Promise((resolve, reject) => execFile(binary, args, (e, out, err) => (e ? reject(new Error(err.trim() || e.message)) : resolve(out))))
}

/**
 * A map's name and pictures (`wc3 publish-info`), the pictures written
 * to a folder of their own.
 * @returns {Promise<{name: string, preview: string | null, minimap: string | null, folder: string}>}
 */
async function mapInfo(binary, map) {
    const folder = fs.mkdtempSync(path.join(os.tmpdir(), 'wc3-publish-'))
    try {
        return {...JSON.parse(await run(binary, ['publish-info', map, folder])), folder}
    } catch (e) {
        fs.rmSync(folder, {recursive: true, force: true})
        throw e
    }
}

/** A file's SHA-256 (hex), read as a stream. */
const sha256 = file => new Promise((resolve, reject) => {
    const hash = crypto.createHash('sha256')
    fs.createReadStream(file).on('data', d => hash.update(d)).on('error', reject).on('end', () => resolve(hash.digest('hex')))
})

const mb = n => (n < 1048576 ? `${Math.ceil(n / 1024)} KB` : `${(n / 1048576).toFixed(1)} MB`)

/** A step that stops publishing: its message shown (not waited on). */
class Stop extends Error {}

/**
 * @param {import('vscode').ExtensionContext} context
 * @param {(arg: unknown, title: string) => Promise<string | null>} pickManifest
 * @param {() => string | null} binary the `wc3` binary
 */
function registerWarRaft(context, pickManifest, binary) {
    /** The sign-ins asked for, by their state (the answer's must match). */
    const pending = new Map()
    const out = window.createOutputChannel('WC3 Publish')
    const log = s => out.appendLine(`[${new Date().toLocaleTimeString()}] ${s}`)

    // Who's signed in: in the status bar.
    const bar = window.createStatusBarItem(StatusBarAlignment.Left, 0)
    bar.command = 'wc3.warraft.account'
    let account = null
    const showAccount = me => {
        account = me
        bar.text = me ? `$(account) ${me.name}` : '$(sign-in) WarRaft'
        bar.tooltip = me ? `Signed in to WarRaft (${site()}) as ${me.name}` : 'Sign in to WarRaft (by Discord, in the browser), once'
        bar.show()
    }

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
        showAccount(me)
        window.showInformationMessage(`WC3: signed in to WarRaft${me ? ` as ${me.name}` : ''} (till you sign out or revoke it on the site).`)
        return got
    }

    /** The token, signing in first if there's none (or it was revoked). */
    const signedIn = async () => {
        let t = await token()
        const me = t && await request('GET', 'me', {token: t}).catch(() => null)
        if (me) {
            showAccount(me)
            return t
        }
        if (t) await context.secrets.delete(secretKey())
        showAccount(null)
        const go = await window.showInformationMessage('WC3: publishing needs signing in to WarRaft, once (by Discord, in the browser).', 'Sign In')
        if (go !== 'Sign In') return null
        return signIn()
    }

    /** What the project's [publish] says (its document's text). */
    const readPublish = async manifest => {
        const text = (await workspace.openTextDocument(Uri.file(manifest))).getText()
        const one = key => edit.get(text, 'publish', key).map(edit.unvalue).pop() || null
        return {version: one('version'), post: one('post')}
    }

    /** `[publish]`'s keys set (manifest-edit.js), through the document, saved. */
    const writePublish = async (manifest, values) => {
        const doc = await workspace.openTextDocument(Uri.file(manifest))
        let text = doc.getText()
        for (const [key, v] of Object.entries(values)) text = edit.set(text, 'publish', key, [edit.value(v)])
        const change = new WorkspaceEdit()
        change.replace(doc.uri, new Range(doc.positionAt(0), doc.positionAt(doc.getText().length)), text)
        await workspace.applyEdit(change)
        await doc.save()
    }

    /** The version: given, or picked (a step on from the last, or typed). */
    const pickVersion = async (given, last) => {
        if (given !== undefined) {
            const problem = versionProblem(given, last)
            if (problem) throw new Stop(`the version ${given}: ${problem}`)
            return given
        }
        const next = nextVersions(last)
        const items = [
            {label: next.patch, description: 'patch', detail: 'Fixes only'},
            {label: next.minor, description: 'minor', detail: 'New things, nothing broken'},
            {label: next.major, description: 'major', detail: 'Changes that break what was'},
            {label: 'Another version…', description: 'a pre-release (1.3.0-beta.1) or any higher'},
        ].filter((it, i, all) => all.findIndex(x => x.label === it.label) === i)
        const picked = await window.showQuickPick(items, {title: `Publish to WarRaft: the version${last ? ` (the last: ${last})` : ' (the first)'}`, ignoreFocusOut: true})
        if (!picked) return null
        if (picked.label !== 'Another version…') return picked.label
        return (await window.showInputBox({
            title: 'Publish to WarRaft: the version',
            prompt: last ? `Semantic, higher than ${last}` : 'Semantic: 1.0.0, 0.9.1, 1.0.0-beta.1',
            value: next.patch,
            ignoreFocusOut: true,
            validateInput: v => versionProblem(v.trim(), last),
        }))?.trim() ?? null
    }

    /**
     * `arg`: a file (a menu's), or `{manifest, version}`: given (a
     * script's: the version not asked, nothing asked before sending).
     */
    const publish = async arg => {
        const given = arg && !(arg instanceof Uri) && typeof arg === 'object' ? arg : {}
        const scripted = given.manifest !== undefined
        const manifest = given.manifest ?? await pickManifest(arg, 'Publish the map of which project?')
        if (!manifest) throw new Stop('no wc3.bni in the workspace or above the active file')
        const root = path.dirname(manifest)
        const exe = binary()
        if (!exe) throw new Stop('no wc3 binary for this system')
        out.clear()
        log(`Publishing ${manifest} to ${site()}`)

        log('1. Signing in')
        const t = await signedIn()
        if (!t) return null
        log(`   as ${account?.name}`)

        log('2. [publish] of wc3.bni')
        const known = await readPublish(manifest)
        let post = known.post ?? ''
        // The map's post deleted on the site: published as new.
        if (post && !await request('GET', `posts/${post}`).catch(() => null)) {
            log(`   the map's post ${post} is gone from the site: a new one`)
            post = ''
        }
        // A last version that isn't semantic (an old one): none to be higher than.
        const last = semver(known.version) ? known.version : null
        log(`   last version ${known.version ?? 'none'}${known.version && !last ? ' (not semantic: any)' : ''}, the map's post ${post || 'none'}`)

        log('3. The version')
        const version = await pickVersion(given.version, last)
        if (!version) return null
        log(`   ${version}`)
        // A new version's post: what's new in it, if anything's said (the
        // map's what matters: never required, no CHANGELOG.md needed).
        let notes = null
        if (post) {
            notes = given.notes ?? changelog(root, version)
            if (notes) log(`   what's new: ${given.notes ? 'given' : 'CHANGELOG.md'}`)
            else if (!scripted) {
                notes = (await window.showInputBox({
                    title: `Publish to WarRaft: what's new in ${version} (optional)`,
                    prompt: 'A line or two for the version\'s post, markdown. Empty (Enter or Escape): none',
                    placeholder: 'Nothing: just the map',
                    ignoreFocusOut: true,
                }))?.trim() || null
            }
            if (!notes) log('   what\'s new: none (the post is the version and its file)')
            else if (!given.notes && !changelog(root, version)) log('   what\'s new: typed')
        }

        log('4. Building the map')
        const built = await commands.executeCommand('wc3.build', Uri.file(manifest))
        if (!built) return null
        if (built.code !== 0) throw new Stop('the map has to build without errors first (see the output "WC3 Build")')
        const map = /^[^:\n]+: (.+?) \(\d+ files/m.exec(built.output)?.[1]
        if (!map || !fs.existsSync(map)) throw new Stop('where the build wrote the map is unknown (see the output "WC3 Build")')
        log(`   ${map}`)

        log('5. Its name and pictures')
        const info = await mapInfo(exe, map)
        try {
            const name = info.name || path.basename(root)
            log(`   "${name}"; preview ${info.preview ? 'yes' : 'none'}, minimap ${info.minimap ? 'yes' : 'none'}`)

            log('6. The room on the site')
            // The pictures with the map's own post only.
            // Each with its hash: bytes the site has take no room (a
            // user's limit takes only their own new uploads).
            const sizes = await Promise.all([map, ...(post ? [] : [info.preview, info.minimap])].filter(Boolean).map(async f => ({f, size: fs.statSync(f).size, image: f !== map, sha: await sha256(f)})))
            const sha = Object.fromEntries(sizes.map(x => [x.f, x.sha]))
            const have = `have=${sizes.map(x => x.sha).join(',')}`
            const room = await request('GET', post ? `files?map=${post}&version=${encodeURIComponent(version)}&${have}` : `files?${have}`, {token: t}).catch(e => {
                throw new Stop(`the site's limits couldn't be read (GET /api/files): ${e.message}`)
            })
            const limits = room?.limits
            if (!limits || typeof room.used !== 'number') throw new Stop(`the site's limits couldn't be read (GET /api/files gave ${JSON.stringify(room)?.slice(0, 120)})`)
            const list = sizes.map(x => `${path.basename(x.f)} ${mb(x.size)}`).join(', ')
            log(`   limits: a file up to ${mb(limits.file)}, an image up to ${mb(limits.image)}, your files together up to ${mb(limits.user)} (used ${mb(room.used)})`)
            log(`   sending: ${list}`)
            for (const x of sizes) {
                const max = x.image ? limits.image : limits.file
                if (x.size > max) throw new Stop(`${path.basename(x.f)} is ${mb(x.size)}: over the site's limit for ${x.image ? 'an image' : 'a file'}, ${mb(max)}`)
            }
            const had = sizes.filter(x => room.have?.includes(x.sha))
            if (had.length) log(`   on the site already (taking no room): ${had.map(x => path.basename(x.f)).join(', ')}`)
            const need = sizes.filter(x => !had.includes(x)).reduce((n, x) => n + x.size, 0)
            // A version's upload frees the ones it updates (same major).
            const freed = room.freed ?? 0
            if (freed) log(`   the versions it updates free ${mb(freed)}`)
            const free = Math.max(0, limits.user - room.used + freed)
            if (need > free) throw new Stop(`no room: sending ${mb(need)} (${list}), your limit is ${mb(limits.user)} for all your files, ${mb(room.used)} used, ${mb(free)} free. Delete old files on the site's "Мои файлы" (${site()}/files)`)
            log(`   ${mb(need)} of ${mb(free)} free`)

            // The map's post's text: the project's README.md, if it has one.
            const readme = post ? null : fs.readdirSync(root).find(f => f.toLowerCase() === 'readme.md')
            const body = post ? notes : readme ? fs.readFileSync(path.join(root, readme), 'utf8').trim() : ''
            const own = !post && /^<title>/m.test(body)
            const title = own ? null : post ? `${name} ${version}` : name

            log('7. Asked')
            if (!scripted) {
                const what = [
                    `${post ? 'A new version of' : 'The map'} "${name}" ${version}${last ? ` (after ${last})` : ''}`,
                    `${path.basename(map)}: ${mb(sizes[0].size)}`,
                    ...(post
                        ? [`What's new: ${!notes ? 'nothing said' : notes.length > 300 ? `${notes.slice(0, 300)}…` : notes}`]
                        : [`Pictures: ${[info.preview && 'preview', info.minimap && 'minimap'].filter(Boolean).join(', ') || 'none'}`,
                            `Text: ${readme ? `${readme}${own ? ' (its own title)' : ''}` : 'none (no README.md)'}`]),
                    `Room: ${mb(need)} of ${mb(free)} free`,
                    `To: ${site()}, as ${account?.name}`,
                ].join('\n')
                const go = await window.showInformationMessage('Publish to WarRaft?', {modal: true, detail: what}, 'Publish')
                if (go !== 'Publish') {
                    log('   not published')
                    return null
                }
            }

            log('8. Uploading')
            const result = await window.withProgress({location: ProgressLocation.Notification, title: `WC3: publishing ${name} ${version}…`}, async p => {
                let shown = 0
                const file = await request('POST', 'files', {
                    token: t,
                    file: map,
                    headers: {'X-Name': encodeURIComponent(path.basename(map)), 'X-SHA256': sha[map], 'X-Version': encodeURIComponent(version), ...(post ? {'X-Map': post} : {})},
                    progress: (sent, total) => {
                        const now = Math.floor(sent / total * 90)
                        if (now > shown) {
                            p.report({increment: now - shown, message: `${Math.round(sent / total * 100)}%`})
                            shown = now
                        }
                    },
                })
                log(`   ${path.basename(map)}: ${file.id}`)
                p.report({message: 'pictures'})
                const pictures = {}
                for (const key of post ? [] : ['preview', 'minimap']) {
                    if (!info[key]) continue
                    pictures[key] = (await request('POST', 'files', {token: t, file: info[key], headers: {'X-Name': encodeURIComponent(path.basename(info[key])), 'X-SHA256': sha[info[key]]}})).id
                    log(`   ${key}: ${pictures[key]}`)
                }
                p.report({message: 'the post'})
                const head = [
                    title && `<title>${title}</title>`,
                    !post && '<tags>map</tags>',
                    post && `<reply>${post}</reply>`,
                    `<files>${file.id}</files>`,
                    ...Object.entries(pictures).map(([k, id]) => `<${k}>${id}</${k}>`),
                ].filter(Boolean).join('\n')
                const made = await request('POST', 'posts', {token: t, json: {text: body ? `${head}\n\n${body}` : head}})
                return {file, id: made.id}
            })
            log(`   the post ${site()}/post/${result.id}`)

            log('9. wc3.bni')
            const mapPost = post || result.id
            await writePublish(manifest, {version, post: mapPost})
            log(`   [publish] version=${version} post=${mapPost}`)
            window.showInformationMessage(`WC3: ${name} ${version} published on WarRaft.`, 'Open').then(go => {
                if (go) env.openExternal(Uri.parse(`${site()}/post/${result.id}`))
            })
            return {post: result.id, mapPost, file: result.file}
        } finally {
            fs.rmSync(info.folder, {recursive: true, force: true})
        }
    }

    context.subscriptions.push(
        out,
        bar,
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
            showAccount(null)
            window.showInformationMessage('WC3: signed out of WarRaft (the token stays on the site till revoked there: "Мои файлы").')
        }),
        commands.registerCommand('wc3.warraft.account', async () => {
            const items = account
                ? [{label: '$(globe) Open WarRaft', go: () => env.openExternal(Uri.parse(site()))}, {label: '$(folder) My files and tokens', go: () => env.openExternal(Uri.parse(`${site()}/files`))}, {label: '$(sign-out) Sign out', go: () => commands.executeCommand('wc3.warraft.signOut')}]
                : [{label: '$(sign-in) Sign in to WarRaft', go: () => commands.executeCommand('wc3.warraft.signIn')}]
            const picked = await window.showQuickPick(items, {title: account ? `WarRaft: ${account.name}` : 'WarRaft'})
            picked?.go()
        }),
        commands.registerCommand('wc3.publish', arg => publish(arg).catch(e => {
            // Shown, not waited on (a script's call gets its answer).
            log(`   stopped: ${e.message}`)
            window.showErrorMessage(`WC3: not published: ${e.message}`)
            return null
        })),
    )
    // Who's signed in, shown from the start (the token kept).
    token().then(t => (t ? request('GET', 'me', {token: t}).catch(() => null) : null)).then(showAccount)
    // For the tests: a token as if signed in (the browser's part skipped).
    return {setToken: t => context.secrets.store(secretKey(), t)}
}

module.exports = {registerWarRaft, semver, compareVersions, nextVersions, versionProblem}
