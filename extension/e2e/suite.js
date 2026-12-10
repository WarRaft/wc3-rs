/**
 * The tests in the editor, run by `run.js` in a VS Code of its own: the
 * World Editor driven as a user would (the page's messages through the
 * extension's `test` export), each step checked and written to `log.txt`.
 * Only the work in hand has steps: a step goes when its work is done.
 */
const vscode = require('vscode')
const fs = require('fs')
const path = require('path')
const os = require('os')

/**
 * The steps of the work in hand (`node e2e/run.js current`); `all` runs
 * every step.
 */
const CURRENT = ['split', 'fix-saves']

const out = process.env.E2E_OUT
const map = process.env.E2E_MAP
const log = line => fs.appendFileSync(path.join(out, 'log.txt'), line + '\n')
const sleep = ms => new Promise(r => setTimeout(r, ms))

/** The binary the extension runs: the packaged one. */
const binary = () => path.join(__dirname, '..', 'bin', 'wc3-macos')

/** Waits for `what` to be truthy (and gives it back), or fails saying `why`. */
async function until(what, why, ms = 20000) {
    const end = Date.now() + ms
    for (;;) {
        const v = await what()
        if (v) return v
        if (Date.now() > end) throw new Error(`timed out: ${why}`)
        await sleep(100)
    }
}

let shots = 0
/**
 * A screenshot of the screen, named: asked of `run.js` (a file it
 * watches), so the terminal's Screen Recording is the one it needs.
 */
async function shot(name) {
    // Notifications ("extensions are disabled" ...): not in the pictures.
    await vscode.commands.executeCommand('notifications.clearAll')
    await sleep(800)
    const file = path.join(out, `${String(++shots).padStart(2, '0')}-${name}.png`)
    const done = path.join(out, 'shot.done')
    fs.rmSync(done, {force: true})
    fs.writeFileSync(path.join(out, 'shot.request'), file)
    const end = Date.now() + 10000
    while (!fs.existsSync(done) && Date.now() < end) await sleep(100)
    const said = fs.existsSync(done) ? fs.readFileSync(done, 'utf8') : 'run.js did not answer'
    log(said ? `  no screenshot: ${said.trim()}` : `  screenshot ${path.basename(file)}`)
}

function check(ok, what) {
    if (!ok) throw new Error(`failed: ${what}`)
    log(`  ok: ${what}`)
}

/**
 * The steps, in the order they run, each its name (`run.js`'s list),
 * whether it works in the World Editor (opened before the first of
 * those, closed after the last: `open`, `close`) and the steps it needs
 * run before it.
 */
async function steps(only) {
    const ext = vscode.extensions.all.find(e => e.packageJSON.name === 'wc3' && e.packageJSON.publisher === 'WarRaft')
    const api = (await ext.activate()).test
    await vscode.commands.executeCommand('workbench.action.closeAllEditors')
    // "Extensions are disabled" (the others are, on purpose): not in the screenshots.
    await vscode.commands.executeCommand('notifications.clearAll')
    const manifest = vscode.Uri.file(path.join(path.dirname(map), 'wc3.bni'))
    const root = path.dirname(manifest.fsPath)
    let we
    const open = async () => {
        log('the World Editor opened from the button over wc3.bni: the map shown, its terrain drawn')
        we = await vscode.commands.executeCommand('wc3.editor.open', manifest, {groupId: 1})
        check(!!we && api.worldEditors.get(root) === we, 'one editor, of the project')
        // (Reforged's storage, opened cold, takes a while: E2E_HD.)
        await until(() => we.map || we.error, 'the page shows the map', 180000)
        check(!!we.map, `the map shown${we.error ? `, not: ${we.error}` : ''}`)
        await until(() => we.drawn || we.error, 'the terrain drawn', 240000)
        check(!!we.drawn && !we.error, `the terrain drawn${we.error ? `, not: ${we.error}` : ''}`)
    }
    const close = async () => {
        await vscode.commands.executeCommand('wc3.editor.close', {root})
        check(!api.worldEditors.has(root), 'closed: no editor of the project')
        await vscode.commands.executeCommand('workbench.action.closeAllEditors')
    }
    const STEPS = [
        {name: 'preview-glow', run: async () => {
            log('A preview with a transparent background (as made for the site): additive light (a glow, particles\' quads) its brightness of opacity, no black boxes. Power Generator (CrystalShield): drawn over black and over white, its still written')
            const host = await vscode.commands.executeCommand('wc3.model.previewHost', 'WC3: Model previews')
            const view = await host.open(root, 'Doodads\\Cityscape\\Props\\CrystalShield\\CrystalShield.mdx')
            const dir = path.join(out, 'preview')
            fs.mkdirSync(dir, {recursive: true})
            let r
            try {
                for (let i = 0; i < 40; i++) {
                    await sleep(i ? 500 : 800)
                    r = await vscode.commands.executeCommand('wc3.model.frames', {
                        uri: view.document.uri.toString(), square: 256, still: true, to: dir, name: 'crystal',
                        camera: {zoom: 0.8},
                        show: {grid: false, bones: false, attachments: false, collisions: false, events: false, sounds: false},
                        frames: {format: 'webp', fps: 15, max: 15, quality: 0.9, angles: 1, transparent: true},
                    })
                    if (r?.ok || (r && r.error !== 'nothing drawn')) break
                }
            } finally {
                host.close(view)
            }
            log(`  ${JSON.stringify(r)}`)
            check(!!r?.ok && r.files.some(f => f.endsWith('_still.webp')), 'the still written')
        }},
        {name: 'split', run: async () => {
            log('A map\'s script split into files from the button over a .j (wc3.jass.split): triggers with their variables and helpers, JassHelper\'s structs and libraries, cJass\'s, the map\'s, shared functions and globals; nothing lost, the file removed. On a deprotected map\'s script: E2E_SPLIT, else Last Guards\' src/main.j')
            const given = process.env.E2E_SPLIT || '/Volumes/TrascendSSD/Work/Last-Guards/src/main.j'
            const file = path.join(root, 'split', 'main.j')
            fs.mkdirSync(path.dirname(file), {recursive: true})
            check(fs.existsSync(given), `${given} there`)
            fs.copyFileSync(given, file)
            const src = fs.readFileSync(file, 'utf8')
            const functions = (src.match(/^\s*function\s+\w+/gm) || []).length
            await vscode.window.showTextDocument(vscode.Uri.file(file))
            await shot('split-before')
            const done = await vscode.commands.executeCommand('wc3.jass.split', vscode.Uri.file(file), {yes: true})
            check(!!done, 'split')
            const kinds = {}
            for (const f of done.files) kinds[f.path.split('/')[0]] = (kinds[f.path.split('/')[0]] || 0) + 1
            log(`  ${done.files.length} files: ${JSON.stringify(kinds)}`)
            check(!fs.existsSync(file), 'the file removed')
            check(done.files.every(f => fs.existsSync(path.join(done.to, f.path))), 'every file written')
            const written = done.files.map(f => fs.readFileSync(path.join(done.to, f.path), 'utf8')).join('\n')
            check((written.match(/^\s*function\s+\w+/gm) || []).length === functions, `every function there, once (${functions})`)
            check(written.split('\n').filter(l => l.trim()).length >= src.split('\n').filter(l => l.trim() && !/^\s*(globals|endglobals)\s*$/.test(l)).length, 'no line lost')
            check(kinds.triggers > 0 && fs.existsSync(path.join(done.to, 'map.j')), 'triggers and the map\'s')
            await vscode.window.showTextDocument(vscode.Uri.file(path.join(done.to, done.files.find(f => f.path.startsWith('triggers/')).path)))
            await shot('split-trigger')
        }},
        {name: 'fix-saves', run: async () => {
            log('Fix after Split into Files (wc3.fix over a file of the split): every file it changes saved, no tab of them left open but the ones open before')
            const dir = path.join(root, 'split', 'main')
            check(fs.existsSync(dir), 'the split there (step split first)')
            const map = path.join(dir, 'map.j')
            const before = vscode.window.tabGroups.all.flatMap(g => g.tabs).filter(t => t.input?.uri).map(t => t.input.uri.fsPath)
            await vscode.window.showTextDocument(vscode.Uri.file(map))
            const open = new Set([...before, map])
            const done = await until(async () => {
                const r = await vscode.commands.executeCommand('wc3.fix')
                return r?.files ? r : null
            }, 'Fix changing something', 120000)
            log(`  ${JSON.stringify(done)}`)
            check(done.files > 1, `files changed (${done.files})`)
            const dirty = vscode.workspace.textDocuments.filter(d => d.isDirty && d.uri.scheme === 'file').map(d => d.uri.fsPath)
            check(!dirty.length, `nothing unsaved (${dirty.length})`)
            const extra = vscode.window.tabGroups.all.flatMap(g => g.tabs).filter(t => t.input?.uri && !open.has(t.input.uri.fsPath))
            check(!extra.length, `no tab opened (${extra.map(t => t.label).join(', ')})`)
            await shot('fix-saves')
        }},
        {name: 'publish', run: async () => {
            log('Publish to WarRaft and a map uploaded on the site: one way. The site makes the same post of both: <map></map>, the map\'s name its title, its preview and minimap; a version\'s title the map\'s and its version. Needs a WarRaft site (E2E_SITE, website-rs run with a Mongo) and a token made on it (E2E_SITE_TOKEN)')
            const site = process.env.E2E_SITE
            const token = process.env.E2E_SITE_TOKEN
            check(!!site && !!token, 'E2E_SITE and E2E_SITE_TOKEN given')
            await vscode.workspace.getConfiguration('wc3').update('warraft.url', site, vscode.ConfigurationTarget.Global)
            await api.warraft.setToken(token)
            const get = async route => (await fetch(`${site}/api/${route}`, {headers: {Authorization: `Bearer ${token}`, 'X-Lang': 'en'}})).json()
            fs.rmSync(path.join(root, 'README.md'), {force: true})
            const shape = p => ({map: p.text.includes('<map></map>'), title: p.title, preview: !!p.preview, minimap: !!p.minimap, tags: p.tags.map(t => t.id)})

            // From the editor.
            const first = await vscode.commands.executeCommand('wc3.publish', {manifest: manifest.fsPath, version: '1.0.0'})
            check(!!first?.post && first.post === first.mapPost, `the map's post made: ${JSON.stringify(first)}`)
            const fromEditor = (await get(`posts/${first.post}`)).post
            log(`  from the editor: ${JSON.stringify(shape(fromEditor))}`)
            check(fromEditor.text.includes('<map></map>') && fromEditor.title && fromEditor.tags.some(t => t.id === 'map'), 'a map\'s post: <map></map>, a title (the map\'s name), #map')
            check(fromEditor.preview || fromEditor.minimap, 'its pictures, taken out of the map by the site')

            // The same file uploaded on the site, a post of it alone.
            const bytes = fs.readFileSync(path.join(root, 'map.w3x'))
            const up = await (await fetch(`${site}/api/files`, {method: 'POST', headers: {Authorization: `Bearer ${token}`, 'X-Name': 'site.w3x', 'Content-Length': String(bytes.length)}, body: bytes})).json()
            check(!!up.id, `uploaded on the site: ${JSON.stringify(up).slice(0, 200)}`)
            const made = await (await fetch(`${site}/api/posts`, {method: 'POST', headers: {Authorization: `Bearer ${token}`, 'Content-Type': 'application/json'}, body: JSON.stringify({text: `<files>${up.id}</files>`})})).json()
            const fromSite = (await get(`posts/${made.id}`)).post
            log(`  from the site: ${JSON.stringify(shape(fromSite))}`)
            const a = shape(fromEditor), b = shape(fromSite)
            check(a.map === b.map && a.preview === b.preview && a.minimap === b.minimap && a.tags.join() === b.tags.join(), 'the same post of both (kind, pictures, tags)')

            // A version: answering it, its title the map's and the version.
            const second = await vscode.commands.executeCommand('wc3.publish', {manifest: manifest.fsPath, version: '1.1.0'})
            const v = (await get(`posts/${second.post}`)).post
            check(second?.mapPost === first.post && v.answers.includes(first.post) && v.title === `${fromEditor.title} 1.1.0` && !v.text.includes('<map></map>'), `version 1.1.0 answers it, titled "${v.title}", not a map's post`)
            await shot('published')
        }},
        {name: 'natives-library', run: async () => {
            log('the game\'s natives named in the code: function.defaultLibrary, in JASS and Lua')
            const files = {'lib.j': ['function L takes nothing returns real', '    call L()', '    return GetUnitX(null)', 'endfunction', ''], 'lib.lua': ['L()', 'GetUnitX(nil)', '']}
            for (const [name, lines] of Object.entries(files)) {
                const file = path.join(root, 'src', name)
                fs.mkdirSync(path.dirname(file), {recursive: true})
                fs.writeFileSync(file, lines.join('\n'))
                const doc = await vscode.workspace.openTextDocument(vscode.Uri.file(file))
                await vscode.window.showTextDocument(doc)
                const legend = await until(() => vscode.commands.executeCommand('vscode.provideDocumentSemanticTokensLegend', doc.uri), 'the legend')
                const library = 1 << legend.tokenModifiers.indexOf('defaultLibrary')
                const at = lines.findIndex(l => l.includes('GetUnitX'))
                const col = lines[at].indexOf('GetUnitX')
                const own = lines.findIndex(l => /\bL\(/.test(l))
                const mods = (data, line, c) => {
                    let [l, ch] = [0, 0]
                    for (let i = 0; i < data.length; i += 5) {
                        if (data[i] > 0) ch = 0
                        l += data[i]
                        ch += data[i + 1]
                        if (l === line && ch === c) return data[i + 4]
                    }
                    return null
                }
                const got = await until(async () => {
                    const t = await vscode.commands.executeCommand('vscode.provideDocumentSemanticTokens', doc.uri)
                    const m = t && mods(t.data, at, col)
                    return m !== null && (m & library) ? t : null
                }, `${name}: GetUnitX the default library`, 30000)
                check(true, `${name}: GetUnitX is function.defaultLibrary`)
                const mine = mods(got.data, own, lines[own].indexOf('L('))
                check(mine !== null && !(mine & library), `${name}: L (the code's own) isn't`)
                await vscode.commands.executeCommand('workbench.action.closeAllEditors')
                fs.rmSync(file)
            }
        }},
    ]
    // What's run: `only`'s names (all without it), with what they need.
    const names = new Set(only ?? STEPS.map(st => st.name))
    for (const n of names) if (!STEPS.some(st => st.name === n)) throw new Error(`no step ${n}: ${STEPS.map(st => st.name).join(', ')}`)
    for (const st of [...STEPS].reverse()) if (names.has(st.name)) for (const n of st.needs ?? []) names.add(n)
    const chosen = STEPS.filter(st => names.has(st.name))
    log(`steps: ${chosen.map(st => st.name).join(', ')}`)
    let opened = false
    for (const st of chosen) {
        if (st.editor && !opened) {
            await open()
            opened = true
        } else if (!st.editor && opened) {
            await close()
            opened = false
        }
        await st.run()
    }
    if (opened) await close()
}

module.exports.run = async () => {
    log(`e2e ${new Date().toISOString()}`)
    try {
        const which = process.env.E2E_STEPS || 'all'
        await steps(which === 'all' ? null : which === 'current' ? CURRENT : which.split(','))
        log('all passed')
    } catch (e) {
        log(`FAILED: ${e.stack || e.message}`)
        await shot('failed')
        throw e
    }
}
