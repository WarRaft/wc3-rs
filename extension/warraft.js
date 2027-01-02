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
//   5. the room: the map's size against the site's limits and what the
//      user uses (nothing sent when it won't fit);
//   6. what's to be published shown, and asked;
//   7. the map uploaded, the post made: the same as a map uploaded on the
//      site (the site makes the rest of it, one way: `<map></map>`, the
//      title, the preview and minimap out of the map; website-rs
//      posts.rs, maps.rs). The first time the map's own: the file and the
//      project's README.md (a post's text, its elements the site's). After
//      that a version's, answering it (<reply>): the file, what's new;
//   8. `[publish] version=` and `post=` written to wc3.bni by its
//      helpers (manifest-edit.js, the Project Settings page's: the key's
//      line only, the rest of the text as it was), the document saved.
//
// Publishing assets (`wc3.publishAsset`: the models and textures picked
// in the explorer, or the one open; the site's asset store, website-rs
// README "Asset store", "Bundles"):
//   1. signed in;
//   2. what's uploaded (`wc3 asset-plan`): the files, a model's portrait
//      beside it, and of a model every file it names (found through the project's layers, in no
//      project through the game known, else beside it; theirs in turn),
//      what's named first; any found nowhere said. Which are the game's
//      and which the site has already it says itself, by their pixels;
//   3. of several models: a post each (called as their files), or one
//      (variants of a thing). Of one post: the title (the file's name)
//      and, optional, the game's path it replaces (`<gamepath>`) and a
//      text: none needed;
//   4. shown and asked; then each uploaded as an asset (`X-As: asset`, a
//      model with `X-Asset-Files`: its paths to what the site gave);
//   5. the models taken apart by the site (`POST /api/elements`: the
//      one place for it), a texture that's missing picked from those
//      uploaded before or left so, an icon's model picked when its name
//      doesn't say (then a `settings.bni` says it); the post made: the
//      title, the files, the game's path, the text.

const {commands, window, workspace, env, Uri, ProgressLocation, WorkspaceEdit, Range, StatusBarAlignment} = require('vscode')
const crypto = require('crypto')
const fs = require('fs')
const os = require('os')
const path = require('path')
const zlib = require('zlib')
const edit = require('./manifest-edit')
const {DRAWER, dressed, fetchModel, drawPreview, filesOf} = require('./previews')
const {send} = require('./site-request')
const {manifestOf, settingsText, fileFor, textOf, writeSettings, runWc3} = require('./project')
const {gameUri, modelUri, pathOf} = require('./uris')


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
async function request(method, route, o = {}) {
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
    const res = await send({method, url: `${site()}/api/${route}`, headers, body, file: o.file, progress: sent => o.progress?.(sent, size), said: s => said(s)})
    let text
    try {
        const raw = res.body
        const enc = (res.headers['content-encoding'] ?? '').toLowerCase()
        text = (enc === 'gzip' ? zlib.gunzipSync(raw) : enc === 'br' ? zlib.brotliDecompressSync(raw) : enc === 'deflate' ? zlib.inflateSync(raw) : raw).toString('utf8')
    } catch (e) {
        throw new Error(`${method} /api/${route}: ${res.status}, a body not read (${e.message})`)
    }
    let v
    try {
        v = JSON.parse(text)
    } catch (_) {
        const start = text.replace(/\s+/g, ' ').trim().slice(0, 120)
        throw new Error(`${method} /api/${route}: ${res.status} ${res.message}, not JSON${start ? `: "${start}"` : ' (empty)'}`)
    }
    if (res.status >= 200 && res.status < 300) return v
    throw new Error(v?.error ?? `${res.status} ${res.message}`)
}

/** What `request` says of its way there: the log's (`registerWarRaft`). */
let said = _ => {}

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
async function run(binary, args) {
    const r = await runWc3(binary, args)
    if (r.code !== 0) throw new Error(r.err.trim() || `wc3 ${args[0]} ended (${r.code})`)
    return r.out
}

const mb = n => (n < 1048576 ? `${Math.ceil(n / 1024)} KB` : `${(n / 1048576).toFixed(1)} MB`)

/** A step that stops publishing: its message shown (not waited on). */
class Stop extends Error {}

/**
 * What a map's script says of an asset put in it: its reference; of an
 * attachment (`at`: the point its post says) the line that puts it on a unit
 * (the point as the game's own data has it: `hand,left`).
 */
function forCode(reference, at) {
    return at ? `call AddSpecialEffectTarget("${reference}", u, "${at.trim().split(/[\s,]+/).join(',')}")` : reference
}

/**
 * @param {import('vscode').ExtensionContext} context
 * @param {(arg: unknown, title: string) => Promise<string | null>} pickManifest
 * @param {() => string | null} binary the `wc3` binary
 * @param {import('./game-folder').Games} games
 */
function registerWarRaft(context, pickManifest, binary, games) {
    /** The sign-ins asked for, by their state (the answer's must match). */
    const pending = new Map()
    const out = window.createOutputChannel('WC3 Publish')
    /** The log's lines shown elsewhere too, while asked for (the previews' panel). */
    let heard = null
    const log = s => {
        const line = `[${new Date().toLocaleTimeString()}] ${s}`
        out.appendLine(line)
        heard?.(line)
    }
    said = log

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

    // The token of this window's sign-in, by its key: what VS Code's
    // storage is slow or unable to keep is known till the window closes.
    /** @type {{key: string, token: string} | null} */
    let kept = null
    /** `p`, or an error: VS Code's storage of secrets may never answer. */
    const soon = p => {
        let timer
        return Promise.race([p, new Promise((_, no) => (timer = setTimeout(() => no(new Error("no answer in 4 s")), 4000)))]).finally(() => clearTimeout(timer))
    }
    /** The token kept, or none (one that can't be read is none: said in the log). */
    const token = async () => {
        if (kept?.key === secretKey()) return kept.token
        try {
            return await soon(context.secrets.get(secretKey()))
        } catch (e) {
            log(`The sign-in kept by VS Code not read: ${e.message}`)
            return undefined
        }
    }
    const forget = () => {
        kept = null
        return soon(context.secrets.delete(secretKey())).catch(e => log(`The sign-in not deleted from VS Code's storage: ${e.message}`))
    }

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
        kept = {key: secretKey(), token: got}
        await soon(context.secrets.store(secretKey(), got)).catch(e => log(`The sign-in not kept by VS Code (till this window closes only): ${e.message}`))
        const me = await request('GET', 'me', {token: got}).catch(() => null)
        showAccount(me)
        window.showInformationMessage(`WC3: signed in to WarRaft${me ? ` as ${me.name}` : ''} (till you sign out or revoke it on the site).`)
        return got
    }

    /**
     * The token in force and whose it is, or null: none, or revoked (the
     * site answers `null`: forgotten). The site not reached is an error,
     * the token kept.
     */
    const current = async () => {
        log('Reading the sign-in kept by VS Code')
        const t = await token()
        log(t ? `There is one: asking ${site()} whose it is` : 'There is none')
        const me = t ? await request('GET', 'me', {token: t}).catch(e => {
            throw new Stop(`${site()} didn't answer (${e.message}): try again`)
        }) : null
        if (t) log(me ? `Signed in as ${me.name}` : 'Revoked on the site: forgotten')
        if (t && !me) await forget()
        showAccount(me)
        return me ? {t, me} : null
    }

    /**
     * The token, signing in first if there's none. Asked in a dialog, not
     * a notification: that one goes under the bell by itself, and the
     * command seems to do nothing.
     *
     * @param {string} what what needs it ("Making model previews")
     */
    const signedIn = async what => {
        const now = await current()
        if (now) return now.t
        log(`${what}: not signed in to ${site()}, asked to`)
        const go = await window.showInformationMessage(`${what} needs signing in to WarRaft`, {modal: true, detail: 'Once, by Discord, in the browser.'}, 'Sign In')
        if (go !== 'Sign In') return null
        return signIn()
    }

    /** What the project's [publish] says (its document's text). */
    const readPublish = async manifest => {
        const text = settingsText(manifest)
        const one = key => edit.get(text, 'publish', key).map(edit.unvalue).pop() || null
        return {version: one('version'), post: one('post')}
    }

    /** `[publish]`'s keys set (manifest-edit.js), through the document, saved. */
    const writePublish = async (manifest, values) => {
        const file = fileFor(manifest, 'publish')
        let text = textOf(file)
        for (const [key, v] of Object.entries(values)) text = edit.set(text, 'publish', key, [edit.value(v)])
        await writeSettings(file, text)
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
        const t = await signedIn('Publishing')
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

        log('5. The room on the site')
        const size = fs.statSync(map).size
        const room = await request('GET', post ? `files?map=${post}&version=${encodeURIComponent(version)}` : 'files', {token: t}).catch(e => {
            throw new Stop(`the site's limits couldn't be read (GET /api/files): ${e.message}`)
        })
        const limits = room?.limits
        if (!limits || typeof room.used !== 'number') throw new Stop(`the site's limits couldn't be read (GET /api/files gave ${JSON.stringify(room)?.slice(0, 120)})`)
        log(`   limits: a file up to ${mb(limits.file)}, your files together up to ${mb(limits.user)} (used ${mb(room.used)})`)
        if (size > limits.file) throw new Stop(`${path.basename(map)} is ${mb(size)}: over the site's limit for a file, ${mb(limits.file)}`)
        // A version's upload frees the ones it updates (same major).
        const freed = room.freed ?? 0
        if (freed) log(`   the versions it updates free ${mb(freed)}`)
        const free = Math.max(0, limits.user - room.used + freed)
        if (size > free) throw new Stop(`no room: the map is ${mb(size)}, your limit is ${mb(limits.user)} for all your files, ${mb(room.used)} used, ${mb(free)} free. Delete old files on the site's "Мои файлы" (${site()}/files)`)
        log(`   ${mb(size)} of ${mb(free)} free`)

        // The map's post's text: the project's README.md, if it has one.
        // The rest the site makes of the map, as of one uploaded there (its
        // posts.rs: <map></map>, the title, the preview and minimap).
        const readme = post ? null : fs.readdirSync(root).find(f => f.toLowerCase() === 'readme.md')
        const body = post ? notes : readme ? fs.readFileSync(path.join(root, readme), 'utf8').trim() : ''

        log('6. Asked')
        if (!scripted) {
            const what = [
                `${post ? 'A new version of the map' : 'The map'} ${path.basename(map)} ${version}${last ? ` (after ${last})` : ''}: ${mb(size)}`,
                post
                    ? `What's new: ${!notes ? 'nothing said' : notes.length > 300 ? `${notes.slice(0, 300)}…` : notes}`
                    : `Text: ${readme ?? 'none (no README.md)'}; the title, preview and minimap the site takes from the map`,
                `Room: ${mb(size)} of ${mb(free)} free`,
                `To: ${site()}, as ${account?.name}`,
            ].join('\n')
            const go = await window.showInformationMessage('Publish to WarRaft?', {modal: true, detail: what}, 'Publish')
            if (go !== 'Publish') {
                log('   not published')
                return null
            }
        }

        log('7. Uploading')
        const result = await window.withProgress({location: ProgressLocation.Notification, title: `WC3: publishing ${path.basename(map)} ${version}…`}, async p => {
            let shown = 0
            const file = await request('POST', 'files', {
                token: t,
                file: map,
                headers: {'X-Name': encodeURIComponent(path.basename(map)), 'X-Version': encodeURIComponent(version), ...(post ? {'X-Map': post} : {})},
                progress: (sent, total) => {
                    const now = Math.floor(sent / total * 90)
                    if (now > shown) {
                        p.report({increment: now - shown, message: `${Math.round(sent / total * 100)}%`})
                        shown = now
                    }
                },
            })
            log(`   ${path.basename(map)}: ${file.id}`)
            p.report({message: 'the post'})
            const head = [post && `<reply>${post}</reply>`, `<files>${file.id}</files>`].filter(Boolean).join('\n')
            const made = await request('POST', 'posts', {token: t, json: {text: body ? `${head}\n\n${body}` : head}})
            return {file, id: made.id}
        })
        log(`   the post ${site()}/post/${result.id}`)

        log('8. wc3.bni')
        const mapPost = post || result.id
        await writePublish(manifest, {version, post: mapPost})
        log(`   [publish] version=${version} post=${mapPost}`)
        window.showInformationMessage(`WC3: ${path.basename(map)} ${version} published on WarRaft.`, 'Open').then(go => {
            if (go) env.openExternal(Uri.parse(`${site()}/post/${result.id}`))
        })
        return {post: result.id, mapPost, file: result.file}
    }

    /**
     * A model's or a texture's post on the site opened here (its "Open in
     * VS Code": `vscode://WarRaft.wc3/open?site=&post=`): the game's from
     * the game of a project picked (as its storage explorer opens it, a
     * model with the game's textures); one uploaded downloaded into a
     * folder of its own, a model with the textures uploaded with it
     * (named `<key>.<ext>`, as it names them) and the post's other models
     * and textures (files attached, not assets: by their names), and
     * opened. The game's textures a model names: the viewer's Game line. Only the site
     * set (`wc3.warraft.url`): a link to another isn't followed.
     * `look`, `skin` (the post's address has them): as it's shown there,
     * `openWorn`. `{post, manifest}`: a script's (its project).
     */
    async function openFromSite({site: from, post, look, skin, manifest} = {}) {
        if (from && new URL(from).origin !== new URL(site()).origin) throw new Stop(`a link of ${from}, not of the site set (${site()}: the setting wc3.warraft.url)`)
        if (!/^[0-9a-f]{24}$/.test(post ?? '')) throw new Stop('no post')
        const got = await request('GET', `posts/${post}`, {})
        const p = got.post ?? got
        const kind = p.tags?.some(t => t.id === 'model') ? 'model' : p.tags?.some(t => t.id === 'texture') ? 'texture' : null
        if (!kind) throw new Stop(`${p.title ?? post}: not a model's or a texture's post`)
        if (kind === 'model' && (look || skin)) {
            const at = await openWorn(p, post, {look, skin, manifest})
            if (at !== undefined) return at
        }
        const files = (p.files ?? []).filter(f => !f.gone && !f.replaced_by)
        const ofKind = files.filter(f => (kind === 'model' ? /\.(mdx|mdl)$/i : /\.(blp|tga|dds)$/i).test(f.name))
        // The model itself before its portrait.
        const file = ofKind.find(f => f.asset) ?? ofKind.find(f => !/_portrait\.\w+$/i.test(f.name)) ?? ofKind[0] ?? files.find(f => f.game)
        // The game's: from the user's own game.
        if (file?.game || (!file && p.gamepaths?.length)) {
            const gamepath = (p.text.match(/<gamepath>([^<]+)<\/gamepath>/) ?? [])[1]
            if (!gamepath) throw new Stop(`${p.title}: the game's, but no <gamepath>`)
            const m = manifest ?? await pickManifest(undefined, `Open ${p.title ?? gamepath} from the game of which project?`)
            if (!m) return null
            await commands.executeCommand('wc3.storage.openFile', {root: path.dirname(m), graphics: '', name: gamepath.trim()})
            return {opened: gamepath.trim(), from: 'game'}
        }
        if (!file) throw new Stop(`${p.title ?? post}: no ${kind}'s file in it`)
        const dir = path.join(os.tmpdir(), 'wc3-warraft', post)
        fs.mkdirSync(dir, {recursive: true})
        const bytes = async url => {
            const r = await send({method: 'GET', url: String(new URL(url, site())), headers: {'Accept-Encoding': 'identity'}, said: log})
            if (r.status !== 200) throw new Error(`${url}: ${r.status}`)
            return r.body
        }
        // A name is the site's word: never a path out of the folder.
        const place = f => path.join(dir, path.win32.basename(f.name))
        const at = place(file)
        fs.writeFileSync(at, await bytes(file.url))
        if (kind === 'model') {
            for (const f of files) {
                if (f !== file && !f.asset && !f.game && /\.(mdx|mdl|blp|tga|dds)$/i.test(f.name)) fs.writeFileSync(place(f), await bytes(f.url))
            }
        }
        for (const t of p.textures ?? []) {
            if (!t.file || !t.key) continue
            // Where the model names it (`path`: the name it was uploaded with), never out of the folder.
            const parts = path.win32.normalize(t.path || t.file.name).split('\\').filter(x => x && x !== '..' && !x.includes(':'))
            const to = path.join(dir, ...parts)
            fs.mkdirSync(path.dirname(to), {recursive: true})
            fs.writeFileSync(to, await bytes(t.file.url))
        }
        if (kind === 'model') await commands.executeCommand('vscode.openWith', modelUri(at), 'wc3.model', {preview: false})
        else await commands.executeCommand('vscode.open', Uri.file(at), {preview: false})
        return {opened: at, from: 'site'}
    }

    /**
     * The post `p`'s model in the look and the textures picked on its
     * page, written in the model itself: one of the site's under a name
     * no file of the game has (the game's own of its name would be read
     * in its place), one of the game's by its path. The game's model: a
     * copy of it, from the user's own game. Undefined: the site doesn't
     * say (an older one, a post of no model): opened as it is.
     */
    async function openWorn(p, post, {look, skin, manifest}) {
        const q = new URLSearchParams(Object.entries({look, skin}).filter(([, v]) => v))
        const {model: m} = await request('GET', `posts/${post}/assets?${q}`, {})
        if (!m) return undefined
        const bytes = async url => {
            const r = await send({method: 'GET', url: String(new URL(url, site())), headers: {'Accept-Encoding': 'identity'}, said: log})
            if (r.status !== 200) throw new Error(`${url}: ${r.status}`)
            return r.body
        }
        // (Each look a folder of its own: several may be open.)
        const dir = path.join(os.tmpdir(), 'wc3-warraft', post, require('crypto').createHash('sha1').update(String(q)).digest('hex').slice(0, 10))
        fs.mkdirSync(dir, {recursive: true})
        let at, text
        if (m.gamepath) {
            const of = manifest ?? await pickManifest(undefined, `Open ${p.title ?? m.gamepath} from the game of which project?`)
            if (!of) return null
            at = path.join(dir, path.win32.basename(m.gamepath))
            text = Buffer.from(await workspace.fs.readFile(gameUri(path.dirname(of), '', m.gamepath))).toString('utf8')
        } else {
            const f = (p.files ?? []).find(f => f.asset === m.key)
            at = path.join(dir, path.win32.basename(f?.name ?? `${m.key}.mdx`))
            fs.writeFileSync(at, await bytes(`/api/assets/${m.key}/given`))
            text = Buffer.from(await workspace.fs.readFile(modelUri(at))).toString('utf8')
        }
        const picked = new Set((skin ?? '').split(',').map(s => s.split('~')[1]))
        const dress = []
        for (const t of m.worn) {
            // (A replaceable one stays so, its tileset's, unless it's said.)
            if (!/^r?\d+$/.test(t.slot) || (t.slot[0] === 'r' && !look && !picked.has(t.key))) continue
            if (!t.gamepath) {
                const b = await bytes(`/api/assets/${t.key}`)
                const name = `${t.key}.${b.subarray(0, 3).toString('latin1') === 'BLP' ? 'blp' : b.subarray(0, 4).toString('latin1') === 'DDS ' ? 'dds' : 'tga'}`
                fs.writeFileSync(path.join(dir, name), b)
                dress.push({slot: t.slot, path: name})
            } else dress.push({slot: t.slot, path: t.gamepath})
        }
        await workspace.fs.writeFile(modelUri(at), Buffer.from(dressed(text, dress), 'utf8'))
        await commands.executeCommand('vscode.openWith', modelUri(at), 'wc3.model', {preview: false})
        return {opened: at, from: m.gamepath ? 'game' : 'site', dress}
    }

    /**
     * An element of the site's store put in a project's map (its post's
     * "To my map": `vscode://WarRaft.wc3/add?site=&post=&look=&skin=`;
     * the command: its address asked): `wc3 asset-add` writes it in the
     * map's `assets.bni` and downloads its files. Only the project is
     * asked, if there are several. `{manifest}`: a script's.
     */
    async function addAsset(arg) {
        const given = arg && typeof arg === 'object' && !(arg instanceof Uri) ? arg : {}
        let {site: from, post, look, skin, manifest} = given
        if (!post) {
            const address = await window.showInputBox({title: 'WC3: add an asset from WarRaft', prompt: 'The address of a model\'s or a texture\'s post, its look picked there', placeHolder: `${site()}/post/…`, ignoreFocusOut: true})
            if (!address) return null
            let u
            try { u = new URL(address.trim()) } catch { throw new Stop('not an address') }
            from = u.origin
            post = (/^\/post\/([0-9a-f]{24})/.exec(u.pathname) ?? [])[1]
            look = u.searchParams.get('look')
            skin = u.searchParams.get('skin')
        }
        if (from && new URL(from).origin !== new URL(site()).origin) throw new Stop(`a link of ${from}, not of the site set (${site()}: the setting wc3.warraft.url)`)
        if (!/^[0-9a-f]{24}$/.test(post ?? '')) throw new Stop('not a post\'s address')
        const q = new URLSearchParams(Object.entries({look, skin}).filter(([, v]) => v)).toString()
        const said = await request('GET', `posts/${post}/assets${q ? `?${q}` : ''}`, {})
        manifest ??= await pickManifest(arg instanceof Uri ? arg : undefined, `Add ${said.name} to the map of which project?`)
        if (!manifest) return null
        const got = await window.withProgress({location: ProgressLocation.Notification, title: `WC3: ${said.name}…`}, async () =>
            JSON.parse(await run(binary(), ['asset-add', `${site()}/post/${post}${q ? `?${q}` : ''}`, '--project', manifest])))
        for (const a of got.assets) log(`${a.kind} ${a.name}: ${a.reference}`)
        log(`in ${got.written} (${got.downloaded} files downloaded)`)
        got.code = forCode(got.assets[0].reference, said.at)
        window.showInformationMessage(`WC3: in the map: ${got.assets.map(a => a.name).join(', ')}. The object editor's model and icon fields have it in their lists.`, 'Open assets.bni', 'Copy for Code').then(o => {
            if (o === 'Copy for Code') env.clipboard.writeText(got.code)
            else if (o) commands.executeCommand('vscode.open', Uri.file(got.written))
        })
        return got
    }

    /**
     * What making previews needs, asked for in their panel `host`: signed
     * in, with the right, a project (its game draws the game's models);
     * null when the panel is closed. A script's (`given` a manifest or a
     * limit): nothing asked, an error.
     */
    async function previewsReady(host, arg, given) {
        const scripted = given.manifest !== undefined || given.limit !== undefined
        let act = () => {}
        let closed = false
        host.onUi(() => act('button'))
        host.onClose(() => {
            closed = true
            act('closed')
        })
        // What's done, step by step, under what's shown.
        const steps = []
        let shown = {}
        const say = what => {
            shown = what
            host.ask({...shown, log: steps})
        }
        heard = line => {
            steps.push(line)
            host.ask({...shown, log: steps})
        }
        try {
            return await previewsAsked()
        } finally {
            heard = null
        }
        async function previewsAsked() {
            /** `text` with a button, till it's pressed (or the panel closed). */
            const ask = (text, detail, button) => {
                if (scripted) throw new Stop(`${text}: ${detail}`)
                log(`   ${text}: ${detail}`)
                return new Promise(resolve => {
                    act = resolve
                    say({text, detail, button})
                })
            }
            /** Signing in by the browser; its button opens it again (it may have been closed). */
            const signInHere = () => new Promise(resolve => {
                const open = () => {
                    log('Opening the browser to sign in')
                    say({text: 'Signing in…', detail: 'Allow it in the browser: this goes on by itself.', button: 'Open the Browser Again'})
                    signIn().then(t => t && resolve(null), e => resolve(e))
                }
                act = why => (why === 'closed' ? resolve(null) : open())
                open()
            })
            while (!closed) {
                say({text: 'Checking the sign-in…', detail: site()})
                let now
                try {
                    now = await current()
                } catch (e) {
                    await ask('The site isn\'t reached', e.message, 'Try Again')
                    continue
                }
                if (closed) break
                if (!now) {
                    if (await ask('Sign in to WarRaft', 'Making model previews needs it: once, by Discord, in the browser.', 'Sign In') === 'closed') break
                    const e = await signInHere()
                    if (e && !closed) await ask('Not signed in', e.message, 'Try Again')
                    continue
                }
                if (!now.me.rights?.includes('previews')) {
                    await ask('No right "previews"', `${now.me.name} on ${site()}: it's given on your page there.`, 'Check Again')
                    continue
                }
                log('The right "previews" is there; looking for a project')
                const manifest = given.manifest ?? await pickManifest(arg, 'Draw the models with the game of which project?')
                if (closed) break
                if (manifest) {
                    log(`The project: ${manifest}`)
                    // What an older version of this drew is marked by the
                    // site. (An older site has no such request: without.)
                    const r = await request('POST', 'previews/start', {token: now.t, json: DRAWER}).catch(e => (log(`Those of an older version aren't made again: ${e.message}`), null))
                    if (r) log(`Of an older version, made again: ${r.outdated}; not made then, tried once more: ${r.again}`)
                    log('Asking the site for the first models')
                    return {...now, manifest, steps}
                }
                await ask('No project', 'A wc3.bni in the workspace: the game\'s models are drawn by its game.', 'Pick Again')
            }
            return null
        }
    }

    /**
     * Models' previews made here for the site (its right `previews`,
     * website-rs previews.rs): the site hands out a few models without one
     * at a time, each marked taken (others' makers skip it a while); each
     * drawn in the background, in a viewer of the previews' panel
     * (`wc3.model.previewHost`: only the progress shown; previews.js): the
     * game's from the game of the project picked (a `wc3game:` file: its
     * textures the game's, as the game finds them), a user's downloaded
     * with its textures; its `Stand` round as an animated WebP and its
     * one of its frames as a still; both sent, the still as
     * pixels; one that can't be drawn said so to the site (not handed out
     * again). `n` at once, found as it goes: every `WINDOW` made, one more
     * if that went faster than before, else back the other way (1 to half
     * the cores, 6 at most). Paused or stopped from the panel (or closed),
     * or after `{limit}` (a script's).
     *
     * The panel opens first, at once: what's needed before drawing (the
     * sign-in, the right, a project) is said and asked for in it.
     */
    async function makePreviews(arg) {
        const given = arg && typeof arg === 'object' && !(arg instanceof Uri) ? arg : {}
        const WINDOW = 10
        const host = await commands.executeCommand('wc3.model.previewHost', 'WC3: Model previews')
        const ready = await previewsReady(host, arg, given).catch(e => {
            host.dispose()
            throw e
        })
        if (!ready) return null
        const {t, me, manifest, steps} = ready
        const root = path.dirname(manifest)
        const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'wc3-previews-'))
        log(`Model previews for ${site()}, as ${me.name}; the game of ${manifest}`)
        const limit = given.limit ?? Infinity
        const max = Math.max(1, Math.min(6, Math.floor(os.cpus().length / 2)))
        const st = {made: 0, failed: 0, n: Math.min(2, max), max, rate: 0, left: null, paused: false, stopped: false, done: false, state: '', now: new Map(), log: [...steps].reverse()}
        const say = s => {
            log(`   ${s}`)
            st.log.unshift(s)
            st.log.length = Math.min(st.log.length, 30)
        }
        const show = still => host.progress({made: st.made, failed: st.failed, n: st.n, max: st.max, rate: st.rate, left: st.left, paused: st.paused, done: st.done, state: st.state, now: [...st.now.values()], log: st.log, still})
        // Those waiting (paused workers, the loop below) woken by any change.
        const waiting = []
        const wake = () => waiting.splice(0).forEach(r => r())
        const woken = () => new Promise(r => waiting.push(r))
        host.onUi(action => {
            if (action === 'pause') st.paused = !st.paused
            else if (action === 'stop') {
                if (st.done) return host.dispose()
                st.stopped = true
            }
            st.state = st.stopped ? 'stopping: the ones being drawn finished' : st.paused ? 'paused' : ''
            wake()
            show()
        })
        host.onClose(() => {
            st.stopped = true
            wake()
        })

        // The models handed out, taken one by one (more asked for when none are left).
        const queue = []
        let asked = 0
        let claiming = null
        let empty = false
        const take = async () => {
            while (!queue.length && !empty && asked < limit) {
                claiming ??= request('GET', `previews/claim?dress=1&n=${Math.min(Math.max(4, st.n * 2), 8, limit - asked)}`, {token: t}).then(({models, left}) => {
                    asked += models.length
                    queue.push(...models)
                    st.left = left
                    if (!models.length) empty = true
                }).finally(() => (claiming = null))
                await claiming
            }
            return queue.shift() ?? null
        }

        /** What a model is called here: the game's path, else its file's name; a recolour of it, by which. */
        const label = m => (m.look ? `${m.gamepath ?? m.name} (${m.look})` : m.gamepath ?? m.name) ?? m.key
        /** One drawn in a viewer of the panel (previews.js): what was written, or why not. */
        const draw = async m => {
            if (m.gamepath) return drawPreview(host, {root, gamepath: m.gamepath, dress: m.dress, turn: m.turn}, {to: dir, name: m.key})
            try {
                return await drawPreview(host, {file: await fetchModel(site(), m, dir, log), called: m.name, root, turn: m.turn}, {to: dir, name: m.key})
            } finally {
                fs.rmSync(path.join(dir, m.key), {recursive: true, force: true})
            }
        }
        /** One drawn: its files sent, the model's preview kept (or why not). */
        const send = async (m, r) => {
            const base = (m.gamepath ?? m.name ?? m.key).split('\\').pop().replace(/\.[^.]+$/, '')
            // (Nothing moving: the still alone.)
            const {still, animation: anim} = filesOf(r)
            // A connection dropped tried again (twice, a few seconds after).
            const again = async f => {
                for (let i = 0; ; i++) {
                    try {
                        return await f()
                    } catch (e) {
                        if (i >= 2 || e instanceof Stop) throw e
                        await new Promise(r => setTimeout(r, 2000 * (i + 1)))
                    }
                }
            }
            try {
                const s = await again(() => request('POST', 'files', {token: t, file: still, headers: {'X-Name': encodeURIComponent(`${base} preview.webp`), 'X-As': 'pixels'}}))
                const a = anim ? await again(() => request('POST', 'files', {token: t, file: anim, headers: {'X-Name': encodeURIComponent(`${base}.webp`)}})) : null
                await again(() => request('PUT', `previews/${m.key}`, {token: t, json: {still: s.id, animation: a?.id ?? null, turn: m.turn, drawer: DRAWER}}))
                return `data:image/webp;base64,${fs.readFileSync(still).toString('base64')}`
            } finally {
                for (const f of r.files) fs.rmSync(f, {force: true})
            }
        }

        // The speed of the last `WINDOW` made, and `n` moved by it.
        let since = Date.now()
        let counted = 0
        let before = null
        let step = 1
        const tick = () => {
            if (++counted < WINDOW) return
            const rate = counted / ((Date.now() - since) / 60000)
            const was = st.n
            st.rate = rate
            if (before !== null && rate < before * 1.05) step = -step
            if (before === null || rate < before * 0.95 || rate >= before * 1.05) st.n = Math.max(1, Math.min(max, st.n + step))
            say(`${rate.toFixed(1)} a minute at ${was} at once: now ${st.n}`)
            before = rate
            since = Date.now()
            counted = 0
            wake()
        }

        /** Those not read in time once. */
        const late = new Set()
        let running = 0
        const worker = async () => {
            running++
            try {
                while (!st.stopped && running <= st.n) {
                    if (st.paused) {
                        await woken()
                        continue
                    }
                    const m = await take()
                    if (!m) break
                    st.now.set(m.key, label(m))
                    show()
                    let still
                    try {
                        const r = await draw(m)
                        if (!r?.ok) {
                            st.failed++
                            if (st.left) st.left--
                            say(`${label(m)}: ${r?.error ?? 'not drawn'}`)
                            // (Late: the site gives it out again a few minutes after. Twice late: failed.)
                            const again = r?.late && !late.has(m.key)
                            late.add(m.key)
                            if (!again) await request('PUT', `previews/${m.key}`, {token: t, json: {failed: r?.error ?? 'not drawn', late: !!r?.late, drawer: DRAWER}}).catch(() => {})
                        } else {
                            still = await send(m, r)
                            st.made++
                            if (st.left) st.left--
                            log(`   ${label(m)}: ${r.frames} frame(s)`)
                        }
                    } catch (e) {
                        st.failed++
                        say(`${label(m)}: not sent: ${e.message}`)
                    }
                    st.now.delete(m.key)
                    tick()
                    show(still)
                }
            } finally {
                running--
                wake()
            }
        }
        // Workers kept at `n` (one more started when it grows; one leaves when it shrinks).
        const workers = new Set()
        show()
        while (true) {
            while (!st.stopped && !st.paused && running < st.n && (queue.length || (!empty && asked < limit))) {
                const w = worker().finally(() => workers.delete(w))
                workers.add(w)
                await new Promise(r => setTimeout(r, 50))
            }
            if (!workers.size) break
            await Promise.race([woken(), ...workers])
        }
        fs.rmSync(dir, {recursive: true, force: true})
        st.done = true
        st.state = st.stopped ? 'stopped' : empty ? 'none left without a preview' : 'done'
        say(`${st.made} made, ${st.failed} not (${st.state})`)
        show()
        if (given.limit) host.dispose()
        return {made: st.made, failed: st.failed, n: st.n, rate: st.rate}
    }

    /** The most files a post lists (files.rs `for_post`); a model's others are known by what it wears. */
    const POST_FILES = 300

    /** The file a command is about: given (the explorer's), else the active one's. */
    const fileOf = arg => {
        if (arg instanceof Uri) return arg
        const input = window.tabGroups.activeTabGroup.activeTab?.input
        return input?.uri instanceof Uri ? input.uri : window.activeTextEditor?.document.uri ?? null
    }

    /**
     * @param {unknown} arg a file (the explorer's), else the active one's;
     * a script's `{files, title?, gamepath?, text?, each?}`: nothing asked.
     * @param {unknown} [all] every file picked in the explorer
     */
    const publishAsset = async (arg, all) => {
        const given = arg && typeof arg === 'object' && !(arg instanceof Uri) && Array.isArray(arg.files) ? arg : null
        const uris = given ? given.files.map(f => Uri.file(f)) : Array.isArray(all) && all.length ? all : [fileOf(arg)]
        const isModel = name => /\.(mdx|mdl)$/i.test(name)
        const stem = name => path.basename(name).replace(/\.[^.]+$/, '')
        const files = uris.filter(u => u?.scheme === 'file').map(pathOf)
        if (!files.length || !given && !files.every(f => /\.(mdx|mdl|blp|tga|dds)$|[\\/]settings\.bni$/i.test(f))) throw new Stop('models (.mdx .mdl) and textures (.blp .tga .dds) on disk')
        out.show(true)
        log(`Publishing ${files.join(', ')}`)
        log('1. Signed in')
        const t = await signedIn('Publishing')
        if (!t) throw new Stop('not signed in')
        const exe = binary()
        if (!exe) throw new Stop('no wc3 binary')
        const folder = fs.mkdtempSync(path.join(os.tmpdir(), 'wc3-asset-'))
        try {
            log('2. What they need')
            // A model in no project: the game its textures are looked up in.
            let game = null
            if (files.some(f => !/\.(blp|tga|dds|bni)$/i.test(f) && !manifestOf(f))) {
                game = (await games.known())[0] ?? (given ? null : await games.pick({title: 'The game whose files the models name', later: true}))
                if (game === undefined) throw new Stop('cancelled')
                log(`   the game: ${game ?? 'not chosen'}`)
            }
            /** @type {{items: {file: string, name: string, named: Record<string, number>, asked: boolean}[], left: string[], missing: string[], settings: string | null}} */
            const plan = JSON.parse(await run(exe, ['asset-plan', folder, ...(game ? ['--game', game] : []), ...files]))
            for (const i of plan.items) log(`   ${i.name}: ${i.file}`)
            if (plan.settings) log(`   settings.bni: ${plan.settings}`)
            if (plan.left.length) log(`   Reforged's, left as written: ${plan.left.join(', ')}`)
            if (plan.missing.length) log(`   found nowhere: ${plan.missing.join(', ')}`)

            log('3. The post')
            // The models that are things of their own: not a portrait of one, nor thrown by one's emitter.
            const thrown = new Set(plan.items.flatMap(i => Object.values(i.named)))
            const stems = new Set(plan.items.map(i => stem(i.name).toLowerCase()))
            const models = plan.items.filter((i, n) => i.asked && isModel(i.name) && !thrown.has(n) && !stems.has(/^(.+)_portrait$/i.exec(stem(i.name))?.[1].toLowerCase()))
            let each = !!given?.each && models.length > 1
            if (!given && models.length > 1) {
                const picked = await window.showQuickPick([
                    {label: `$(files) ${models.length} posts`, detail: 'Each model its own post, called as its file', each: true},
                    {label: '$(file) One post', detail: 'The models are variants of one thing', each: false},
                ], {title: `WC3: publish ${models.length} models`, ignoreFocusOut: true})
                if (!picked) throw new Stop('cancelled')
                each = picked.each
            }
            const ask = async o => (given ? null : window.showInputBox({ignoreFocusOut: true, ...o}))
            const first = stem((models[0] ?? plan.items.find(i => i.asked)).name)
            const title = given?.title ?? (each ? '' : await ask({title: 'WC3: publish an asset (1/3)', prompt: 'The post\'s title', value: first, validateInput: v => (v.trim() ? null : 'a title')}) ?? (given ? first : undefined))
            if (title === undefined) throw new Stop('cancelled')
            const one = !each && models.length < 2
            const gamepath = given ? given.gamepath ?? '' : !one ? '' : await ask({title: 'WC3: publish an asset (2/3)', prompt: 'The game\'s file it replaces (optional): Units\\Orc\\HeroBladeMaster\\HeroBladeMaster.mdx', placeHolder: 'none'})
            if (gamepath === undefined) throw new Stop('cancelled')
            const text = given ? given.text ?? '' : each ? '' : await ask({title: 'WC3: publish an asset (3/3)', prompt: 'A few words about it (optional)', placeHolder: 'none'})
            if (text === undefined) throw new Stop('cancelled')

            log('4. Uploading')
            const size = plan.items.reduce((n, i) => n + fs.statSync(i.file).size, 0)
            const what = each ? `${models.length} models` : `"${title.trim()}"`
            const detail = [
                each ? `A post each: ${models.map(i => stem(i.name)).join(', ')}` : null,
                `${plan.items.length} file${plan.items.length > 1 ? 's' : ''}, ${mb(size)}: ${plan.items.map(i => i.name).join(', ')}`,
                plan.items.length > 1 ? 'What the site has already (the game\'s files too) is kept once.' : null,
                plan.left.length ? `Reforged's, left as written: ${plan.left.length}` : null,
                plan.missing.length ? `Found nowhere: ${plan.missing.join(', ')}` : null,
                gamepath.trim() ? `Replaces: ${gamepath.trim()}` : null,
            ].filter(Boolean).join('\n')
            log(`   ${detail.replace(/\n/g, '\n   ')}`)
            const go = given ? 'Publish' : await window.showInformationMessage(`Publish ${what} to WarRaft?`, {modal: true, detail}, 'Publish')
            if (go !== 'Publish') throw new Stop('cancelled')
            return await window.withProgress({location: ProgressLocation.Notification, title: `WC3: publishing ${what}…`}, async p => {
                /** @type {{id: string, asset: string, name: string, game: boolean, mine: boolean}[]} */
                const sent = []
                for (const [n, i] of plan.items.entries()) {
                    p.report({message: `${n + 1}/${plan.items.length} ${i.name}`})
                    const named = Object.fromEntries(Object.entries(i.named).map(([at, k]) => [at, sent[k].id]))
                    const headers = {'X-Name': encodeURIComponent(i.name), 'X-As': 'asset', ...(Object.keys(named).length ? {'X-Asset-Files': encodeURIComponent(JSON.stringify(named))} : {})}
                    const f = await request('POST', 'files', {token: t, file: i.file, headers})
                    log(`   ${i.name}: ${f.game && !f.mine ? `the game's ${f.name}` : f.id}`)
                    sent.push(f)
                }
                // The post's: what's asked for, then what it needs; not the
                // game's. (The game's model in other textures is theirs, though never given out.)
                const order = [...sent.filter((_, n) => plan.items[n].asked && isModel(plan.items[n].name)), ...sent.filter((_, n) => plan.items[n].asked && !isModel(plan.items[n].name)), ...sent.filter((_, n) => !plan.items[n].asked)]
                const mine = [...new Map(order.filter(f => f.mine || !f.game).map(f => [f.id, f])).values()]
                if (!mine.some(f => order.slice(0, plan.items.filter(i => i.asked).length).includes(f))) throw new Stop('the game\'s own: the site has it')
                // The models as the site takes them apart, with what's missing chosen.
                let pack = null
                if (models.length) {
                    p.report({message: 'taking apart'})
                    const [fill, icons] = [{}, {}]
                    const settings = plan.settings ? fs.readFileSync(plan.settings, 'utf8') : ''
                    const apart = () => request('POST', 'elements', {token: t, json: {files: [...new Set(sent.map(f => f.id))], fill, icons, settings}})
                    pack = await apart()
                    for (const m of given ? [] : pack.missing.filter(m => m.maybe.length)) {
                        const picked = await window.showQuickPick([
                            ...m.maybe.map(x => ({label: x.name, description: x.key.slice(0, 12), key: x.key})),
                            {label: '$(warning) Publish without it', description: 'shown as missing', key: null},
                        ], {title: `WC3: ${m.name} isn't here; one you uploaded before?`, ignoreFocusOut: true})
                        if (!picked) throw new Stop('cancelled (the files stay in My files)')
                        if (picked.key) fill[m.name] = picked.key
                    }
                    // An icon whose name says no model.
                    for (const x of given ? [] : pack.unused.filter(x => !x.model && /^btn/i.test(x.name))) {
                        const free = pack.elements.filter(e => !e.icon && !icons[e.model])
                        if (!free.length) break
                        const picked = await window.showQuickPick([...free.map(e => ({label: e.name, model: e.model})), {label: 'None of them', model: null}], {title: `WC3: whose icon is ${x.name}?`, ignoreFocusOut: true})
                        if (!picked) throw new Stop('cancelled (the files stay in My files)')
                        if (picked.model) icons[picked.model] = x.key
                    }
                    if (Object.keys({...fill, ...icons}).length) pack = await apart()
                    for (const m of pack.missing) log(`   missing: ${m.name} (${m.elements.map(n => pack.elements[n].name).join(', ')})`)
                }
                const post = async (title, files, settings) => {
                    // What names don't say: a file of the post.
                    if (settings) {
                        const file = path.join(folder, 'settings.bni')
                        fs.writeFileSync(file, settings)
                        files = [await request('POST', 'files', {token: t, file, headers: {'X-Name': 'settings.bni'}}), ...files]
                        log(`   settings.bni: ${files[0].id}`)
                    }
                    // Its kind: the site's Models, Textures.
                    const kind = models.length ? 'model' : 'texture'
                    const head = [`<title>${title.trim()}</title>`, `<${kind}></${kind}>`, `<files>${files.slice(0, POST_FILES).map(f => f.id).join(' ')}</files>`, gamepath.trim() && `<gamepath>${gamepath.trim()}</gamepath>`].filter(Boolean).join('\n')
                    const {id} = await request('POST', 'posts', {token: t, json: {text: text.trim() ? `${head}\n\n${text.trim()}` : head}})
                    log(`   the post ${site()}/post/${id}`)
                    return id
                }
                const posts = []
                if (each) {
                    for (const [n, e] of pack.elements.entries()) {
                        p.report({message: `post ${n + 1}/${pack.elements.length} ${e.name}`})
                        const keys = new Set([e.model, e.portrait, e.icon, ...e.textures.map(x => x.key)])
                        // Alone in its post: the title is its name.
                        posts.push(await post(e.name, mine.filter(f => keys.has(f.asset)), e.settings))
                    }
                    if (pack.unused.length) log(`   in no post (no model uses them): ${pack.unused.map(x => x.name).join(', ')}`)
                } else {
                    posts.push(await post(title, mine, pack?.settings))
                }
                const open = each ? `${site()}/files` : `${site()}/post/${posts[0]}`
                window.showInformationMessage(`WC3: ${what} published on WarRaft.`, 'Open').then(o => {
                    if (o) env.openExternal(Uri.parse(open))
                })
                return {posts, files: plan.items.length, missing: pack?.missing.map(m => m.name) ?? []}
            })
        } finally {
            fs.rmSync(folder, {recursive: true, force: true})
        }
    }

    context.subscriptions.push(
        out,
        bar,
        window.registerUriHandler({
            handleUri(uri) {
                // A post's "Open in VS Code" (a model's or a texture's).
                if (uri.path === '/open') {
                    const q = new URLSearchParams(uri.query)
                    commands.executeCommand('wc3.warraft.open', Object.fromEntries(q))
                    return
                }
                // "To my map": the look picked there.
                if (uri.path === '/add') {
                    commands.executeCommand('wc3.asset.add', Object.fromEntries(new URLSearchParams(uri.query)))
                    return
                }
                if (uri.path !== '/auth') return
                const q = new URLSearchParams(uri.query)
                const resolve = pending.get(q.get('state') ?? '')
                // Only an answer to a sign-in asked for here.
                if (resolve && q.get('token')) resolve(q.get('token'))
            },
        }),
        commands.registerCommand('wc3.warraft.open', arg => openFromSite(arg).catch(e => {
            log(`   not opened: ${e.message}`)
            window.showErrorMessage(`WC3: not opened: ${e.message}`)
            return {error: e.message}
        })),
        commands.registerCommand('wc3.asset.add', arg => addAsset(arg).catch(e => {
            log(`   not added: ${e.message}`)
            window.showErrorMessage(`WC3: not added: ${e.message}`)
            return {error: e.message}
        })),
        commands.registerCommand('wc3.asset.download', async arg => {
            const manifest = await pickManifest(arg, 'Download the assets of which project?')
            if (!manifest) return null
            const r = await runWc3(binary(), ['assets', '--project', manifest])
            if (r.code !== 0) window.showErrorMessage(`WC3: ${r.err.trim()}`)
            else window.showInformationMessage(`WC3: assets downloaded: ${JSON.parse(r.out).downloaded} (the others are here already).`)
            return r.code === 0 ? JSON.parse(r.out) : {error: r.err.trim()}
        }),
        commands.registerCommand('wc3.warraft.signIn', () => signIn().catch(e => window.showErrorMessage(`WC3: ${e.message}`))),
        commands.registerCommand('wc3.warraft.signOut', async () => {
            await forget()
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
        // No button: the command palette's (those with the site's right
        // `previews`).
        commands.registerCommand('wc3.makePreviews', arg => makePreviews(arg).catch(e => {
            log(`   stopped: ${e.message}`)
            window.showErrorMessage(`WC3: previews stopped: ${e.message}`)
            return {error: e.message}
        })),
        commands.registerCommand('wc3.publishAsset', (arg, all) => publishAsset(arg, all).catch(e => {
            log(`   stopped: ${e.message}`)
            window.showErrorMessage(`WC3: not published: ${e.message}`)
            return null
        })),
        commands.registerCommand('wc3.publish', arg => publish(arg).catch(e => {
            // Shown, not waited on (a script's call gets why: `{error}`).
            log(`   stopped: ${e.message}`)
            window.showErrorMessage(`WC3: not published: ${e.message}`)
            return arg?.manifest ? {error: e.message} : null
        })),
    )
    // Who's signed in, shown from the start (the token kept).
    token().then(t => (t ? request('GET', 'me', {token: t}).catch(() => null) : null)).then(showAccount)
    // For the tests: a token as if signed in (the browser's part skipped).
    return {setToken: t => {
        kept = null
        return context.secrets.store(secretKey(), t)
    }}
}

module.exports = {registerWarRaft, forCode, semver, compareVersions, nextVersions, versionProblem}
