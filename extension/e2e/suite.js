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
const CURRENT = ['editor-missing']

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
        {name: 'editor-missing', run: async () => {
            log("A project's folder taken for a map: the World Editor says what its roots don't have and offers where; a root made, then the map chosen as one, and it opens")
            const project = path.join(root, 'folder-map')
            fs.mkdirSync(project, {recursive: true})
            fs.writeFileSync(path.join(project, 'wc3.bni'), fs.readFileSync(manifest.fsPath, 'utf8').replace(/\[map\][^[]*/, ''))
            const we = await vscode.commands.executeCommand('wc3.editor.open', {root: project})
            await until(() => we.asked === 1, 'it says the project names no root', 60000)
            check(we.missing.what === 'open' && we.missing.names.length === 0, `asked: ${JSON.stringify(we.missing)}`)
            await shot('editor-missing-no-root')
            // The real choice: "Create a folder as a new root" (the second), its folder without a dialog.
            we.test = {create: path.join(project, 'map')}
            await vscode.commands.executeCommand('workbench.action.quickOpenSelectNext')
            await sleep(300)
            await vscode.commands.executeCommand('workbench.action.acceptSelectedQuickOpenItem')
            await until(() => /root=map/.test(fs.readFileSync(path.join(project, 'wc3.bni'), 'utf8')), 'the root written in wc3.bni')
            check(fs.existsSync(path.join(project, 'map')), 'the folder made and named as a root')
            // Still no terrain: asked again, the map chosen as a root.
            await until(() => we.asked === 2, 'asked for the terrain', 60000)
            check(we.missing.names[0] === 'war3map.w3e', `asked: ${JSON.stringify(we.missing)}`)
            await shot('editor-missing-terrain')
            fs.copyFileSync(map, path.join(project, 'map.w3x'))
            we.test = {choose: path.join(project, 'map.w3x'), pick: items => items.find(i => i.choose)}
            await vscode.commands.executeCommand('workbench.action.closeQuickOpen')
            await sleep(300)
            // Asked again by a reload (the quick pick closed above answered nothing).
            we.child.stdin.write(Buffer.from([0, 0, 0, 0, 16]))
            await until(() => we.drawn, 'the map opens', 180000)
            check(/root=map\nroot=map\.w3x/.test(fs.readFileSync(path.join(project, 'wc3.bni'), 'utf8')), 'both roots, in order')
            await shot('editor-missing-opened')
            await vscode.commands.executeCommand('wc3.editor.close', {root: project})
            fs.rmSync(project, {recursive: true, force: true})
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
