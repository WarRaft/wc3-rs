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
const CURRENT = ['hd-skin']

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
        {name: 'hd-skin', run: async () => {
            log("Reforged's HD Footman from the game's storage in the model viewer: its skin's bones read as places in the geoset's matrices (MATS), walking as the game shows it")
            await vscode.commands.executeCommand('wc3.storage.openFile', {root, graphics: 'hd', name: 'Units\\Human\\Footman\\Footman.mdx'})
            const [key, view] = await until(() => [...api.modelViews.entries()].find(([k, v]) => k.startsWith('wc3game:') && v.rendered), 'drawn in the model viewer', 180000)
            check(view.info.reforged, `${view.info.name}: version ${view.info.version}, ${view.rendered.geosets} geosets`)
            const walk = view.info.sequences.findIndex(q => /^walk/i.test(q.name))
            check(walk >= 0, `its animations: ${view.info.sequences.map(q => q.name).join(', ')}`)
            await vscode.commands.executeCommand('wc3.model.sequence', {uri: key, index: walk})
            await until(() => view.info.sequence === walk, 'walking', 60000)
            await vscode.commands.executeCommand('wc3.model.test', {uri: key, show: {bones: true}})
            await sleep(1200)
            await shot('hd-footman-walk')
            await vscode.commands.executeCommand('wc3.model.test', {uri: key, show: {bones: false}})
            await sleep(700)
            await shot('hd-footman-walk-2')
            await vscode.commands.executeCommand('workbench.action.closeAllEditors')
        }},
        {name: 'model-delete-nodes', run: async () => {
            log("a model's nodes deleted, the rest renumbered: the footman's left hand bone (its vertices its parent's, what was under it under its parent), an attachment point, by the edit mode's Bones button and the Effects panel; the model drawn and read as before; each an edit of the text, undone by VS Code")
            const file = path.join(root, 'Footman.mdx')
            fs.copyFileSync('/Volumes/TrascendSSD/Work/War3.mpq/extract/Units/Human/Footman/Footman.mdx', file)
            await vscode.commands.executeCommand('vscode.open', vscode.Uri.file(file))
            const key = vscode.Uri.file(file).with({scheme: api.OBJECTS_SCHEME}).toString()
            const v = await until(() => api.modelViews.get(key)?.rendered && api.modelViews.get(key), 'the model drawn', 120000)
            const test = what => vscode.commands.executeCommand('wc3.model.test', {uri: key, ...what})
            const doc = v.document
            const before = doc.getText()
            const nodes = v.info.nodes
            const ids = () => v.info.bones.map(b => b.id).sort((a, b) => a - b)
            const hand = v.info.bones.find(b => b.name === 'Bone_Hand_L') ?? v.info.bones.find(b => /hand/i.test(b.name))
            const under = v.info.bones.filter(b => b.parent === hand.name).map(b => b.name)
            check(!!hand, `${hand.name} (id ${hand.id}, under ${hand.parent}); under it: ${under.join(', ') || 'nothing'}; ${nodes} bones and helpers`)
            await test({change: [{op: 'delete_node', name: hand.name}]})
            await sleep(1500)
            check(/bound to it/.test(v.rendered.said ?? '') || v.info.nodes === nodes, `without rebind: refused (${v.rendered.said})`)
            await test({change: [{op: 'delete_node', name: hand.name, rebind: true}]})
            await until(() => v.info.nodes === nodes - 1, 'deleted', 30000)
            const now = ids()
            check(now.every((id, i) => i === 0 || id > now[i - 1]) && under.every(n => v.info.bones.find(b => b.name === n)?.parent === hand.parent), `${v.rendered.said}; ids still one each, ${under.join(', ') || 'nothing'} under ${hand.parent}`)
            const point = v.info.extras.find(e => e.kind === 'attachment')
            await test({particles: true, openAttachments: true})
            await test({change: [{op: 'delete_node', name: point.name}]})
            await until(() => !v.info.extras.some(e => e.name === point.name), 'the point deleted', 30000)
            check(v.info.extras.filter(e => e.kind === 'attachment').length >= 1, `${v.rendered.said}`)
            await test({show: {bones: true, attachments: true}})
            await sleep(1000)
            await shot('nodes-deleted')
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
