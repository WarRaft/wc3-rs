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
const CURRENT = ['hex-failed']

const out = process.env.E2E_OUT
const map = process.env.E2E_MAP
const log = line => fs.appendFileSync(path.join(out, 'log.txt'), line + '\n')
const sleep = ms => new Promise(r => setTimeout(r, ms))

/** The binary the extension runs: the packaged one. */
const binary = () => path.join(__dirname, '..', 'bin', 'wc3-macos')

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
    // Notifications ("extensions are disabled" ...): not in the pictures.
    await vscode.commands.executeCommand('notifications.clearAll')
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
        {name: 'hex-failed', run: async () => {
            log("A model the editor can't read: its bytes in the hex editor (a canvas), the error over them, what was read marked")
            // MDLX, VERS 800, MODL whose name has a '"' (no MDL text says one; bytes after its end it keeps).
            const u32 = n => { const b = Buffer.alloc(4); b.writeUInt32LE(n); return b }
            const name = Buffer.alloc(80); name.write('a"b', 'latin1')
            const modl = Buffer.concat([name, Buffer.alloc(260), Buffer.alloc(28), u32(0)])
            const bad = path.join(root, 'Bad.mdx')
            fs.writeFileSync(bad, Buffer.concat([Buffer.from('MDLX'), Buffer.from('VERS'), u32(4), u32(800), Buffer.from('MODL'), u32(modl.length), modl]))
            const hex = {shown: api.hex}
            await vscode.commands.executeCommand('vscode.open', vscode.Uri.file(bad))
            const key = vscode.Uri.file(bad).toString()
            const seen = await until(() => (hex.shown.get(key)?.drawn || hex.shown.get(key)?.pageError) && hex.shown.get(key), 'the hex editor opened in its place').catch(e => { throw new Error(e.message + ': ' + JSON.stringify(hex.shown.get(key) ?? null, (k, v) => k === 'document' ? undefined : v)) })
            check(!seen.pageError, `its page fine${seen.pageError ? `, not: ${seen.pageError}` : ''}`)
            check(/a name with '"'/.test(seen.failure?.message ?? ''), `the error over it (${seen.failure?.message})`)
            check(seen.failure.at >= 0x18 && seen.failure.at < seen.drawn.size, `where it stopped: 0x${seen.failure.at?.toString(16)} of ${seen.drawn.size}`)
            check(seen.drawn.sel === seen.failure.at, 'that byte picked')
            check(seen.drawn.canvas[0] === Math.round(seen.drawn.canvas[0]) && seen.drawn.dpr >= 1, `drawn at the pixel ratio ${seen.drawn.dpr} (${seen.drawn.canvas})`)
            await shot('hex-failed')
            // A range (Shift): every number it's enough for, both byte orders.
            seen.panel.webview.postMessage({type: 'select', from: 0, to: 3})
            const side = await until(() => hex.shown.get(key)?.side, 'the side for 4 bytes')
            check(side.includes('4 bytes selected') && side.includes('1481393229') && side.includes('1296321624') && !side.includes('int64'), '"MDLX": uint32 1481393229 little endian, 1296321624 big, no 64-bit')
            hex.shown.get(key).side = null
            seen.panel.webview.postMessage({type: 'select', from: 0, to: 9})
            const ten = await until(() => hex.shown.get(key)?.side, 'the side for 10 bytes')
            check(ten.includes('10 bytes selected') && ten.includes('float64'), '10 bytes: the 64-bit ones too')
            await shot('hex-range')
            // Any file by its right click; Save As copies it.
            await vscode.commands.executeCommand('workbench.action.closeAllEditors')
            await vscode.commands.executeCommand('wc3.hex.open', manifest)
            await until(() => hex.shown.get(manifest.toString())?.drawn, 'wc3.bni in the hex editor')
            check(!hex.shown.get(manifest.toString()).failure, 'no error over it')
            await vscode.commands.executeCommand('workbench.action.closeAllEditors')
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
