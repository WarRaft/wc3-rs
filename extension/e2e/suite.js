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
const CURRENT = ['as-compiler']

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
        {name: 'as-compiler', run: async () => {
            log("AngelScript: the map's script built by AngelScript's own compiler (as-cpp, a worker process), an included file's problem said in it, gone once it's fixed in the editor, the natives registered again when common.j changes")
            const dir = path.join(root, 'as-project')
            const files = {
                'wc3.bni': '[map]\nroot=root\n[code]\nsources=root\n[as]\nnatives=common.j\n',
                'root/common.j': 'type agent extends handle\ntype unit extends agent\nnative GetUnitX takes unit u returns real\n',
                'root/war3map.as': '#include "AS\\\\a.as"\nvoid main() { }\n',
                'root/AS/a.as': 'void f() {\n    unit u = nil;\n    float x = Jass::GetUnitX(u);\n    int y = missing;\n}\n',
            }
            for (const [rel, text] of Object.entries(files)) {
                fs.mkdirSync(path.dirname(path.join(dir, rel)), {recursive: true})
                fs.writeFileSync(path.join(dir, rel), text)
            }
            const uri = vscode.Uri.file(path.join(dir, 'root', 'AS', 'a.as'))
            const doc = await vscode.workspace.openTextDocument(uri)
            await vscode.window.showTextDocument(doc)
            const said = await until(() => vscode.languages.getDiagnostics(uri).find(d => /missing/.test(d.message)), "the compiler's error in a.as", 60000)
            check(said.range.start.line === 3, `at line 4: ${said.message}`)
            check(!vscode.languages.getDiagnostics(uri).some(d => /Jass::|nil|GetUnitX/.test(d.message)), "the natives in Jass::, nil: nothing said of them")
            const script = vscode.Uri.file(path.join(dir, 'root', 'war3map.as'))
            await vscode.workspace.openTextDocument(script)
            await sleep(1500)
            const inScript = vscode.languages.getDiagnostics(script)
            check(!inScript.some(d => d.severity === vscode.DiagnosticSeverity.Error), `war3map.as, its #include: nothing wrong${inScript.length ? ` (${inScript.map(d => d.message).join('; ')})` : ''}`)
            const unused = vscode.languages.getDiagnostics(uri).find(d => /unused variable 'x'/.test(d.message))
            check(unused && unused.range.start.line === 2 && unused.range.start.character === 10 && unused.range.end.character === 11, `an unused variable said at its name (${unused && JSON.stringify(unused.range)})`)
            await shot('as-compiler')
            const fix = new vscode.WorkspaceEdit()
            fix.delete(uri, new vscode.Range(3, 0, 4, 0))
            await vscode.workspace.applyEdit(fix)
            await until(() => !vscode.languages.getDiagnostics(uri).some(d => /missing/.test(d.message)), 'nothing said once fixed (unsaved)', 30000)
            check(true, 'fixed in the editor, not saved: nothing said')
            await vscode.commands.executeCommand('workbench.action.revertAndCloseActiveEditor')
            // The natives changed on disk: the worker registers them again.
            fs.writeFileSync(path.join(dir, 'root', 'common.j'), 'type agent extends handle\ntype unit extends agent\nnative GetUnitY takes unit u returns real\n')
            const gone = await until(() => vscode.languages.getDiagnostics(uri).find(d => /GetUnitX/.test(d.message)), 'common.j changed on disk: its natives registered again', 30000)
            check(gone.range.start.line === 2, `GetUnitX gone from common.j: said at line 3 (${gone.message})`)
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
