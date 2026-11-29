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
const CURRENT = ['model-texanims']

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
        {name: 'model-texanims', run: async () => {
            log("a model's texture animations shown moving and edited in the viewer's Materials, as Retera's: the waygate's (its portal's scrolling, by global sequences); one added turning, a layer given it, the first deleted (the layers renumbered); each an edit of the text, undone by VS Code")
            const file = path.join(root, 'Waygate.mdx')
            fs.copyFileSync('/Volumes/TrascendSSD/Work/War3.mpq/extract/Buildings/Other/Waygate/Waygate.mdx', file)
            await vscode.commands.executeCommand('vscode.open', vscode.Uri.file(file))
            const key = vscode.Uri.file(file).with({scheme: api.OBJECTS_SCHEME}).toString()
            const v = await until(() => api.modelViews.get(key)?.rendered && api.modelViews.get(key), 'the model drawn', 120000)
            const test = what => vscode.commands.executeCommand('wc3.model.test', {uri: key, ...what})
            const doc = v.document
            const before = doc.getText()
            const tas = v.info.textureAnimations
            const layers = () => v.info.materials.flatMap((m, mi) => m.layers.map((l, li) => [mi, li, l.textureAnimation]))
            const users = layers().filter(x => x[2] >= 0)
            check(tas.length === 2 && users.length > 0, `its texture animations: ${tas.map((a, i) => `${i}: translation ${a.translation?.keys.length ?? 0} keys, global ${a.translation?.global}`).join('; ')}; layers with one: ${users.map(u => `material ${u[0]} layer ${u[1]} → ${u[2]}`).join(', ')}`)
            await test({materials: true})
            await sleep(1500)
            await shot('texanims-panel')
            const free = layers().find(x => x[2] < 0)
            await test({change: [
                {op: 'add_texture_animation'},
                {op: 'set_texture_animation_key', index: 2, track: 'rotation', frame: 0, angle: 0},
                {op: 'set_texture_animation_key', index: 2, track: 'rotation', frame: 1000, angle: 90},
                {op: 'set_layer', material: free[0], layer: free[1], texture_animation: 2},
            ]})
            await until(() => v.info.textureAnimations.length === 3, 'a third, turning', 30000)
            const third = v.info.textureAnimations[2]
            check(Math.abs(third.rotation.keys[1].value - 90) < 0.01 && v.info.materials[free[0]].layers[free[1]].textureAnimation === 2, `added: rotation keys ${third.rotation.keys.map(k => `${k.frame}: ${k.value.toFixed(1)}°`).join(', ')}; material ${free[0]} layer ${free[1]} has it`)
            await test({change: [{op: 'delete_texture_animation', index: 0}]})
            await until(() => v.info.textureAnimations.length === 2, 'the first deleted', 30000)
            const now = layers().map(x => x[2])
            check(now.includes(1) && !now.includes(2), `deleted the first: the layers' now ${JSON.stringify(now)} (renumbered)`)
            await sleep(1000)
            await shot('texanims-edited')
            for (let i = 0; i < 2; i++) await vscode.commands.executeCommand('undo')
            await until(() => doc.getText() === before, 'undone', 30000)
            check(!doc.isDirty, 'undone: the text as it was')
            await vscode.commands.executeCommand('workbench.action.closeAllEditors')
            fs.rmSync(file, {force: true})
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
