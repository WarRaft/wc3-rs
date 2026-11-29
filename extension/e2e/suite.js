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
const CURRENT = ['storage']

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
        {name: 'storage', run: async () => {
            log("the storage explorer, as WhiteoutFlakes': the project's game files as folders of tiles, models and textures pictured; one opened read-only in the model viewer, one copied into the project")
            const ex = await vscode.commands.executeCommand('wc3.storage.open', manifest.fsPath)
            check(!!ex, 'opened')
            const s = () => api.storageExplorers.get(root)?.state
            await until(() => s()?.names > 1000, 'its files listed', 120000)
            check(true, `${s().names} files`)
            await vscode.commands.executeCommand('wc3.storage.test', {root, folder: 'Units\\Human\\Footman'})
            await until(() => s()?.folder === 'Units\\Human\\Footman' && s().drawn >= 2, 'its models drawn', 120000)
            check(true, `Units\\Human\\Footman: ${s().shown} tiles, ${s().drawn} models drawn`)
            await shot('storage-footman')
            const drawn = s().thumbs
            await vscode.commands.executeCommand('wc3.storage.test', {root, folder: 'ReplaceableTextures\\TeamColor'})
            await until(() => s()?.folder === 'ReplaceableTextures\\TeamColor' && s().thumbs >= drawn + 5, 'its textures pictured', 120000)
            check(true, `ReplaceableTextures\\TeamColor: ${s().shown} tiles, ${s().thumbs - drawn} textures pictured`)
            await shot('storage-textures')
            await vscode.commands.executeCommand('wc3.storage.test', {root, search: 'footman*.mdx'})
            await until(() => s()?.search === 'footman*.mdx' && s().shown >= 2, 'found')
            check(true, `“footman*.mdx”: ${s().shown} found`)
            // Opened from the game's files: the model viewer, read-only.
            await vscode.commands.executeCommand('wc3.storage.openFile', {root, name: 'Units\\Human\\Footman\\Footman.mdx'})
            const view = await until(() => [...api.modelViews.entries()].find(([k, v]) => k.startsWith('wc3game:') && v.rendered)?.[1], 'drawn in the model viewer', 120000)
            check(view.rendered.geosets === 2 && view.rendered.missing.length === 0, `the game's Footman in the model viewer: ${view.rendered.geosets} geosets, ${view.rendered.textures} textures`)
            await shot('storage-opened')
            const to = path.join(root, 'FootmanCopy.mdx')
            const copied = await vscode.commands.executeCommand('wc3.storage.copy', {root, name: 'Units\\Human\\Footman\\Footman.mdx', to})
            check(copied === to && fs.readFileSync(to).subarray(0, 4).toString() === 'MDLX', `copied into the project: ${path.basename(to)}`)
            await vscode.commands.executeCommand('workbench.action.closeAllEditors')
            fs.rmSync(to, {force: true})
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
