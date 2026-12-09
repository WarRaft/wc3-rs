/**
 * The tests in the editor, run by `run.js` in a VS Code of its own: the
 * World Editor driven as a user would (the page's messages through the
 * extension's `test` export), each step checked and written to `log.txt`.
 * Only the work in hand has steps: a step goes when its work is done.
 */
const vscode = require('vscode')
const fs = require('fs')
const path = require('path')

/**
 * The steps of the work in hand (`node e2e/run.js current`); `all` runs
 * every step.
 */
const CURRENT = ['publishAsset']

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
        {name: 'publishAsset', run: async () => {
            log('Publish Asset to WarRaft: a model and the texture it names beside it uploaded as assets (the texture first, the model naming it by its key), the game\'s texture left; a post of both with its <gamepath>. Needs a WarRaft site (E2E_SITE, website-rs run with a Mongo) and a token made on it (E2E_SITE_TOKEN)')
            const site = process.env.E2E_SITE
            const token = process.env.E2E_SITE_TOKEN
            check(!!site && !!token, 'E2E_SITE and E2E_SITE_TOKEN given')
            await vscode.workspace.getConfiguration('wc3').update('warraft.url', site, vscode.ConfigurationTarget.Global)
            await api.warraft.setToken(token)
            const get = async route => (await fetch(`${site}/api/${route}`, {headers: {Authorization: `Bearer ${token}`, 'X-Lang': 'en'}})).json()
            // A texture of its own (a TGA, 2×2, of this run: new pixels each time) and the game's.
            const dir = path.join(root, 'e2e-asset')
            fs.mkdirSync(dir, {recursive: true})
            const tga = Buffer.alloc(18 + 16)
            tga[2] = 2
            tga.writeUInt16LE(2, 12)
            tga.writeUInt16LE(2, 14)
            tga[16] = 32
            tga[17] = 8
            const stamp = Date.now()
            for (let i = 0; i < 4; i++) tga.writeUInt32LE((((stamp + i * 7919) & 0xffffff) | 0xff000000) >>> 0, 18 + i * 4)
            fs.writeFileSync(path.join(dir, 'Custom.tga'), tga)
            const mdl = ['Version {', '\tFormatVersion 800,', '}', 'Model "E2E" {', '\tBlendTime 150,', '}', 'Textures 2 {', '\tBitmap {', '\t\tImage "e2e-asset\\Custom.tga",', '\t}', '\tBitmap {', '\t\tImage "Textures\\Clouds8x8Fade.blp",', '\t}', '}', '']
            const model = path.join(dir, 'E2E.mdl')
            fs.writeFileSync(model, mdl.join('\n'))
            const done = await vscode.commands.executeCommand('wc3.publishAsset', {file: model, title: 'E2E asset', gamepath: 'Units\\Orc\\Grunt\\Grunt.mdx', text: 'Published by the tests.'})
            check(done?.post && done.files === 2, `published, 2 files: ${JSON.stringify(done)}`)
            const p = (await get(`posts/${done.post}`)).post
            check(p.title === 'E2E asset' && p.gamepaths?.[0] === 'm:units\\orc\\grunt\\grunt', `the post: its title, its game path: ${JSON.stringify({title: p.title, gamepaths: p.gamepaths})}`)
            const models = await get('posts?kind=model')
            check(p.tags.some(t => t.id === 'model') && models.some(m => m.id === done.post), 'a model\'s post (<model></model>): tagged model, among Models')
            const mf = p.files.find(f => f.name === 'E2E.mdx'), tf = p.files.find(f => f.name === 'Custom.tga')
            check(mf?.asset && tf?.asset, `the model (as MDX) and its texture, both assets: ${p.files.map(f => `${f.name} ${f.asset?.slice(0, 8)}`).join(', ')}`)
            const bytes = Buffer.from(await (await fetch(`${site}${mf.url}`)).arrayBuffer()).toString('latin1')
            check(bytes.includes(`${tf.asset}.tga`) && bytes.includes('Textures\\Clouds8x8Fade.blp'), 'the model names its texture by its key, the game\'s as written')
            const variants = await get(`posts?gamepath=${encodeURIComponent('Units/Orc/Grunt/Grunt.mdl')}`)
            check(variants.some(v => v.id === done.post), 'found among the game path\'s variants')
            await shot('asset-published')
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
