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
const CURRENT = ['model-extents']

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
        {name: 'model-extents', run: async () => {
            log("a model's animations' extents measured from their frames in the viewer's Animations: the footman's (each about Blizzard's own), one animation alone, then all; an animation added empty measured as it stands; each an edit of the text, undone by VS Code")
            const file = path.join(root, 'Footman.mdx')
            fs.copyFileSync('/Volumes/TrascendSSD/Work/War3.mpq/extract/Units/Human/Footman/Footman.mdx', file)
            await vscode.commands.executeCommand('vscode.open', vscode.Uri.file(file))
            const key = vscode.Uri.file(file).with({scheme: api.OBJECTS_SCHEME}).toString()
            const v = await until(() => api.modelViews.get(key)?.rendered && api.modelViews.get(key), 'the model drawn', 120000)
            const test = what => vscode.commands.executeCommand('wc3.model.test', {uri: key, ...what})
            const doc = v.document
            const before = doc.getText()
            const theirs = v.info.sequences.map(q => q.radius)
            await test({sequences: true})
            await test({change: [{op: 'add_sequence', name: 'Spell Slam', length: 1000}]})
            await until(() => v.info.sequences.length === theirs.length + 1, 'an empty one', 30000)
            const attack = v.info.sequences.findIndex(q => q.name === 'Attack - 1')
            await test({change: [{op: 'measure_extents', sequence: attack}]})
            await until(() => v.info.sequences[attack].radius !== theirs[attack], 'Attack - 1 measured', 30000)
            check(Math.abs(v.info.sequences[attack].radius - theirs[attack]) < theirs[attack] * 0.1, `${v.rendered.said}; Blizzard's ${theirs[attack].toFixed(1)}`)
            await test({change: [{op: 'measure_extents'}]})
            const stand2 = v.info.sequences.findIndex(q => q.name === 'Stand - 2')
            await until(() => v.info.sequences[stand2].radius !== theirs[stand2], 'all measured', 30000)
            const ours = v.info.sequences.map(q => q.radius)
            const off = theirs.map((r, i) => Math.abs(ours[i] - r) / r)
            const near = off.filter(x => x < 0.1).length
            check(near >= theirs.length - 1, `${near} of ${theirs.length} within a tenth of Blizzard's: ${v.info.sequences.slice(0, theirs.length).map((q, i) => `${q.name} ${theirs[i].toFixed(1)} → ${ours[i].toFixed(1)}`).join(', ')}`)
            const slam = v.info.sequences[theirs.length]
            const stand = v.info.sequences.find(q => q.name === 'Stand - 1')
            check(slam.radius > 0, `the empty one, as it stands: ${slam.radius.toFixed(1)} (Stand - 1 ${stand.radius.toFixed(1)})`)
            await sleep(800)
            await shot('extents')
            for (let i = 0; i < 3; i++) await vscode.commands.executeCommand('undo')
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
