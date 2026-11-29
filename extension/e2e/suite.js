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
const CURRENT = ['map-to-folder']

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
        {name: 'map-to-folder', run: async () => {
            log("Convert Map to Folder: a map's files written into the folder beside it, the project's root in its place; a protected map's kept under the folder for its files without a name; a folder not empty written over only when asked")
            const base = fs.readFileSync(manifest.fsPath, 'utf8').replace(/\[map\][^[]*/, '')
            for (const [name, from] of [['plain', map], ['protected', '/Volumes/TrascendSSD/Work/maps/TD Space War/TD_Space_War_v1.2c.w3x']]) {
                const project = path.join(root, `to-folder-${name}`)
                fs.mkdirSync(project, {recursive: true})
                const file = path.join(project, 'Map.w3x')
                fs.copyFileSync(from, file)
                fs.writeFileSync(path.join(project, 'wc3.bni'), `${base}\n[map]\nroot=Map.w3x\n`)
                const result = await vscode.commands.executeCommand('wc3.map.toFolder', vscode.Uri.file(file), {to: path.join(project, 'Map'), noTrash: true})
                const bni = fs.readFileSync(path.join(project, 'wc3.bni'), 'utf8')
                check(result && !result.error && result.written > 0, `${name}: ${result?.written} files written, ${result?.unnamed} without a name${result?.error ? ` ERROR ${result.error}` : ''}`)
                check(result.kept ? /root=Map\.w3x\nroot=Map\n/.test(bni) : /root=Map\n/.test(bni) && !/Map\.w3x/.test(bni), `${name}: the roots ${JSON.stringify(bni.slice(bni.indexOf('[map]')))}`)
                check(fs.existsSync(path.join(project, 'Map', 'war3map.w3e')), `${name}: war3map.w3e in the folder`)
                check(fs.existsSync(file) === result.kept, `${name}: the map ${result.kept ? 'kept for its files without a name' : 'gone, nothing left in it'}`)
                if (result.kept) {
                    const again = await vscode.commands.executeCommand('wc3.map.toFolder', vscode.Uri.file(file), {to: path.join(project, 'Map'), overwrite: true})
                    check(again.written === result.written, `${name}: written over when asked`)
                }
            }
            await vscode.commands.executeCommand('workbench.view.explorer')
            await vscode.commands.executeCommand('revealInExplorer', vscode.Uri.file(path.join(root, 'to-folder-protected', 'Map', 'war3map.w3e')))
            await sleep(800)
            await shot('map-to-folder')
            for (const name of ['plain', 'protected']) fs.rmSync(path.join(root, `to-folder-${name}`), {recursive: true, force: true})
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
