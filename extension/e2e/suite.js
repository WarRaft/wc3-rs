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
const CURRENT = ['model-view']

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
        {name: 'model-view', run: async () => {
            log("the model viewer's View, as WhiteoutFlakes': the grid, the bones, the attachments and events named where they are, the collision shapes; the game's light of a tileset's day, its time; the speed; the model's own camera (a portrait's)")
            const file = path.join(root, 'Footman.mdx')
            fs.copyFileSync('/Volumes/TrascendSSD/Work/War3.mpq/extract/Units/Human/Footman/Footman.mdx', file)
            await vscode.commands.executeCommand('vscode.open', vscode.Uri.file(file))
            const key = vscode.Uri.file(file).with({scheme: api.OBJECTS_SCHEME}).toString()
            const view = await until(() => api.modelViews.get(key)?.rendered && api.modelViews.get(key), 'the model drawn', 120000)
            const test = what => vscode.commands.executeCommand('wc3.model.test', {uri: key, ...what})
            await test({show: {grid: true, bones: true, attachments: true, events: true, collisions: true}})
            await until(async () => {
                await test({})
                await sleep(100)
                return view.rendered.show?.attachments && view.rendered.labels > 0
            }, 'named', 30000)
            const kinds = view.info.extras.reduce((n, e) => ({...n, [e.kind]: (n[e.kind] ?? 0) + 1}), {})
            check(kinds.attachment > 3 && kinds.event > 0, `its extras: ${JSON.stringify(kinds)}, ${view.rendered.labels} named`)
            check(view.info.tilesets.length > 10 && view.info.light.length === 480, `tilesets: ${view.info.tilesets.length} (${view.info.tilesets.slice(0, 3).map(t => t[1]).join(', ')} …); the light of ${view.info.tileset}: ${view.info.light.length} floats`)
            await shot('view-options')
            await test({tileset: 'N', show: {speed: 0.25, gameLight: true}})
            await until(() => view.info.tileset === 'N', 'Northrend', 30000)
            check(view.info.light.length === 480 && view.rendered.show.speed === 0.25, `Northrend's light; at ×${view.rendered.show.speed}`)
            await shot('view-northrend')
            await vscode.commands.executeCommand('workbench.action.closeAllEditors')
            // A portrait: its camera.
            const portrait = path.join(root, 'Footman_Portrait.mdx')
            fs.copyFileSync('/Volumes/TrascendSSD/Work/War3.mpq/extract/Units/Human/Footman/Footman_Portrait.mdx', portrait)
            await vscode.commands.executeCommand('vscode.open', vscode.Uri.file(portrait))
            const pkey = vscode.Uri.file(portrait).with({scheme: api.OBJECTS_SCHEME}).toString()
            const pv = await until(() => api.modelViews.get(pkey)?.rendered && api.modelViews.get(pkey), 'the portrait drawn', 120000)
            check(pv.rendered.cameras.length > 0, `its cameras: ${pv.rendered.cameras.join(', ')}`)
            await vscode.commands.executeCommand('wc3.model.test', {uri: pkey, show: {camera: 0, grid: false}})
            await until(() => pv.rendered.show.camera === 0, 'through its camera')
            await shot('view-portrait-camera')
            await vscode.commands.executeCommand('workbench.action.closeAllEditors')
            for (const f of [file, portrait]) fs.rmSync(f, {force: true})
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
