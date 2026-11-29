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
const CURRENT = ['model-classic-textures']

const out = process.env.E2E_OUT
const map = process.env.E2E_MAP
const log = line => fs.appendFileSync(path.join(out, 'log.txt'), line + '\n')
const sleep = ms => new Promise(r => setTimeout(r, ms))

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
        {name: 'model-classic-textures', run: async () => {
            log("a Reforged model saved as classic with its textures: BLPs beside it (its team colour a layer under its diffuse), drawn with them in a classic project")
            const hd = path.join(root, 'FootmanHD.mdx')
            const bin = path.join(__dirname, '..', 'bin', 'wc3-macos')
            require('child_process').spawnSync(bin, ['mcp'], {input: [
                JSON.stringify({jsonrpc: '2.0', id: 1, method: 'initialize', params: {protocolVersion: '2024-11-05', capabilities: {}, clientInfo: {name: 'e2e', version: '0'}}}),
                JSON.stringify({jsonrpc: '2.0', id: 2, method: 'tools/call', params: {name: 'casc_read', arguments: {game: '/Volumes/TrascendSSD/Warcraft III', name: 'War3.w3mod:_HD.w3mod:Units/Human/Footman/Footman.mdx', out: hd}}}),
            ].join('\n') + '\n'})
            check(fs.existsSync(hd), "Reforged's Footman out of the storage")
            // Its project: the game's storage (HD), so its textures are found.
            const dir = path.join(root, 'reforged')
            fs.mkdirSync(dir, {recursive: true})
            fs.writeFileSync(path.join(dir, 'wc3.bni'), '[project]\ngame="/Volumes/TrascendSSD/Warcraft III"\nhd=1\n')
            const model = path.join(dir, 'Footman.mdx')
            fs.renameSync(hd, model)
            await vscode.commands.executeCommand('vscode.open', vscode.Uri.file(model))
            const key = vscode.Uri.file(model).with({scheme: api.OBJECTS_SCHEME}).toString()
            const v = await until(() => api.modelViews.get(key)?.rendered && api.modelViews.get(key), 'the Reforged one drawn', 180000)
            check(v.rendered.missing.length === 0, `drawn with its textures (${v.rendered.textures})`)
            const out = path.join(root, 'FootmanClassic.mdx')
            const c = await vscode.commands.executeCommand('wc3.model.export', {uri: key, format: 'classic', to: out})
            check(c?.ok && c.textures.length >= 7, `classic: ${c?.textures?.map(t => path.basename(t)).join(', ')}; ${c?.notes?.join('; ')}`)
            check(c.textures.every(t => fs.readFileSync(t).subarray(0, 4).toString() === 'BLP1'), 'each a BLP1')
            await vscode.commands.executeCommand('workbench.action.closeAllEditors')
            // In the classic project (the Diablo map's, the game's 1.26 files over): its textures beside it, found.
            await vscode.commands.executeCommand('vscode.open', vscode.Uri.file(out))
            const ckey = vscode.Uri.file(out).with({scheme: api.OBJECTS_SCHEME}).toString()
            const cv = await until(() => api.modelViews.get(ckey)?.rendered && api.modelViews.get(ckey), 'the classic one drawn', 120000)
            check(cv.info.version === 800, `version ${cv.info.version}; textures not found: ${cv.rendered.missing.join(', ') || 'none'}`)
            await shot('classic-with-textures')
            await vscode.commands.executeCommand('workbench.action.closeAllEditors')
            for (const f of [out, ...c.textures]) fs.rmSync(f, {force: true})
            fs.rmSync(dir, {recursive: true, force: true})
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
