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
const CURRENT = ['model-export']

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
        {name: 'model-export', run: async () => {
            log("a model exported from the viewer, as WhiteoutFlakes' and Retera's Save As: a glTF binary (.glb) of the classic Footman; a Reforged Footman (out of the game's storage) saved as classic, and that drawn")
            const file = path.join(root, 'Footman.mdx')
            fs.copyFileSync('/Volumes/TrascendSSD/Work/War3.mpq/extract/Units/Human/Footman/Footman.mdx', file)
            await vscode.commands.executeCommand('vscode.open', vscode.Uri.file(file))
            const key = vscode.Uri.file(file).with({scheme: api.OBJECTS_SCHEME}).toString()
            await until(() => api.modelViews.get(key)?.rendered, 'the model drawn', 120000)
            const glb = path.join(root, 'Footman.glb')
            const g = await vscode.commands.executeCommand('wc3.model.export', {uri: key, format: 'gltf', to: glb})
            const head = fs.readFileSync(glb)
            check(g?.ok && head.subarray(0, 4).toString() === 'glTF', `glTF: ${g?.bytes} bytes; ${g?.notes?.join('; ')}`)
            const doc = JSON.parse(head.subarray(20, 20 + head.readUInt32LE(12)).toString())
            check(doc.animations.length === 13 && doc.images.length >= 1 && doc.skins[0].joints.length > 20, `${doc.animations.length} animations, ${doc.images.length} textures, ${doc.skins[0].joints.length} joints`)
            await vscode.commands.executeCommand('workbench.action.closeAllEditors')
            // A Reforged one, out of the storage (the MCP's casc_read), saved as classic.
            const hd = path.join(root, 'FootmanHD.mdx')
            const bin = path.join(__dirname, '..', 'bin', 'wc3-macos')
            const mcp = require('child_process').spawnSync(bin, ['mcp'], {input: [
                JSON.stringify({jsonrpc: '2.0', id: 1, method: 'initialize', params: {protocolVersion: '2024-11-05', capabilities: {}, clientInfo: {name: 'e2e', version: '0'}}}),
                JSON.stringify({jsonrpc: '2.0', id: 2, method: 'tools/call', params: {name: 'casc_read', arguments: {game: '/Volumes/TrascendSSD/Warcraft III', name: 'War3.w3mod:_HD.w3mod:Units/Human/Footman/Footman.mdx', out: hd}}}),
            ].join('\n') + '\n'})
            check(fs.existsSync(hd), `Reforged's Footman out of the storage: ${fs.existsSync(hd) ? fs.statSync(hd).size : mcp.stdout.toString().slice(-300)}`)
            await vscode.commands.executeCommand('vscode.open', vscode.Uri.file(hd))
            const hkey = vscode.Uri.file(hd).with({scheme: api.OBJECTS_SCHEME}).toString()
            const hv = await until(() => api.modelViews.get(hkey)?.rendered && api.modelViews.get(hkey), 'the Reforged one drawn', 180000)
            check(hv.info.version > 800, `version ${hv.info.version}`)
            const classic = path.join(root, 'FootmanClassic.mdx')
            const c = await vscode.commands.executeCommand('wc3.model.export', {uri: hkey, format: 'classic', to: classic})
            check(c?.ok && fs.readFileSync(classic).subarray(0, 4).toString() === 'MDLX', `classic: ${c?.bytes} bytes; ${c?.notes?.join('; ')}`)
            await vscode.commands.executeCommand('workbench.action.closeAllEditors')
            await vscode.commands.executeCommand('vscode.open', vscode.Uri.file(classic))
            const ckey = vscode.Uri.file(classic).with({scheme: api.OBJECTS_SCHEME}).toString()
            const cv = await until(() => api.modelViews.get(ckey)?.rendered && api.modelViews.get(ckey), 'the classic one drawn', 120000)
            check(cv.info.version === 800 && cv.rendered.geosets > 0, `drawn as classic: version ${cv.info.version}, ${cv.rendered.geosets} geosets`)
            await shot('export-classic')
            await vscode.commands.executeCommand('workbench.action.closeAllEditors')
            for (const f of [file, glb, hd, classic]) fs.rmSync(f, {force: true})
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
