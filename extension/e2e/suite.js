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
const CURRENT = ['model-bones']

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
        {name: 'model-bones', run: async () => {
            log('bones and keys in the model viewer: a bone picked and its pivot moved, a bone added under it and put at the top; animating, a frame of Stand, a bone turned and moved there (its keys), its keys there deleted; all of it undone by VS Code')
            const file = path.join(root, 'Footman.mdx')
            fs.copyFileSync('/Volumes/TrascendSSD/Work/War3.mpq/extract/Units/Human/Footman/Footman.mdx', file)
            await vscode.commands.executeCommand('vscode.open', vscode.Uri.file(file))
            const key = vscode.Uri.file(file).with({scheme: api.OBJECTS_SCHEME}).toString()
            const view = await until(() => api.modelViews.get(key)?.rendered && api.modelViews.get(key), 'the model drawn', 120000)
            const test = what => vscode.commands.executeCommand('wc3.model.test', {uri: key, ...what})
            const doc = view.document
            const before = doc.getText()
            const said = async (re, what) => {
                await until(() => re.test(view.rendered.said) && !view.rendered.busy, what, 30000)
                check(true, `${what}: ${view.rendered.said.slice(0, 140)}`)
            }
            const bone = name => view.info.bones.find(b => b.name === name)
            // Editing: a bone's pivot moved.
            await test({editing: true, pickBones: true})
            await until(() => view.rendered.editing && view.rendered.sequence === -2, 'editing', 30000)
            await test({boneNames: ['Bone_Head']})
            const was = bone('Bone_Head').pivot
            await test({drag: {tool: 'move', dx: 0, dy: -40}})
            await said(/Bone_Head.*pivot/, 'its pivot moved')
            await until(() => bone('Bone_Head').pivot[2] > was[2] + 1, 'drawn there')
            check(true, `pivot: ${was.map(Math.round)} → ${bone('Bone_Head').pivot.map(Math.round)}`)
            await shot('bones-pivot')
            // A bone added under it, then put at the top.
            await test({run: 'addBone', name: 'Bone_Plume'})
            await said(/Bone_Plume.*added/, 'a bone added')
            await until(() => bone('Bone_Plume')?.parent === 'Bone_Head', 'under Bone_Head')
            await test({boneNames: ['Bone_Plume'], run: 'parent', parent: ''})
            await said(/at the top/, 'at the top')
            await until(() => bone('Bone_Plume')?.parent === null, 'drawn at the top')
            check(true, 'its parent: none')
            // Animating: Stand at 700; Bone_Head turned and moved there.
            await test({mode: 'animate'})
            await until(() => view.rendered.mode === 'animate' && view.rendered.sequence >= 0 && view.info.skeleton, 'animating', 30000)
            await test({frame: 700, boneNames: ['Bone_Head']})
            await until(() => view.rendered.frame === 700, 'at 700')
            await test({drag: {tool: 'rotate', dx: 80, dy: 0}})
            await said(/Bone_Head" Rotation: the key at 700/, 'turned there')
            await test({drag: {tool: 'move', dx: 30, dy: 0}})
            await said(/Bone_Head" Translation: the key at 700/, 'moved there')
            check(view.rendered.frame === 700 && !view.rendered.playing, 'still at 700')
            await shot('bones-key')
            await test({run: 'keyDelete'})
            await said(/key at 700 deleted/, 'its keys there deleted')
            for (let i = 0; i < 6; i++) await vscode.commands.executeCommand('undo')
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
