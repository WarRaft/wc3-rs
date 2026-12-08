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
const CURRENT = ['actions']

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
        {name: 'actions', run: async () => {
            log('the light bulb: Fix\'s fixes at the cursor\'s line, one a fix; applied; none on a line with nothing to fix')
            const file = path.join(root, 'triggers', 'Setup.j')
            fs.writeFileSync(file, [
                'function A takes nothing returns nothing',
                '    if (1 < 2) then',
                '        call BJDebugMsg("a")',
                '    else',
                '    endif',
                '    if (2 < 3) then',
                '        call BJDebugMsg("b")',
                '    endif',
                'endfunction',
                '',
            ].join('\n'))
            const doc = await vscode.workspace.openTextDocument(vscode.Uri.file(file))
            const editor = await vscode.window.showTextDocument(doc)
            const at = async (line, wanted = true) => {
                const range = new vscode.Range(line, 6, line, 6)
                if (!wanted) {
                    await sleep(1000)
                    return await vscode.commands.executeCommand('vscode.executeCodeActionProvider', doc.uri, range, vscode.CodeActionKind.QuickFix.value) ?? []
                }
                return await until(async () => {
                    let got
                    try {
                        got = await vscode.commands.executeCommand('vscode.executeCodeActionProvider', doc.uri, range, vscode.CodeActionKind.QuickFix.value)
                    } catch {
                        // Canceled while the file opens: asked again.
                        return null
                    }
                    return got?.length ? got : null
                }, `actions at line ${line + 1}`)
            }
            const two = await at(1)
            const titles = two.map(a => a.title)
            check(titles.includes('Remove the redundant parentheses'), `line 2: ${titles.join(' | ')}`)
            check(titles.at(-1) === 'Fix the whole file (WC3 Fix)', 'and the whole file\'s Fix last')
            const else_ = (await at(3)).map(a => a.title)
            check(else_.some(t => /empty 'else'/.test(t)), `line 4: ${else_.join(' | ')}`)
            const none = await at(2, false)
            check(!none.some(a => a.title === 'Remove the redundant parentheses'), `line 3: no parentheses (${none.map(a => a.title).join(' | ') || 'nothing'})`)
            await vscode.workspace.applyEdit(two.find(a => a.title === 'Remove the redundant parentheses').edit)
            check(doc.lineAt(1).text === '    if 1 < 2 then' && doc.lineAt(5).text === '    if (2 < 3) then', `applied on its line alone: ${doc.lineAt(1).text.trim()} / ${doc.lineAt(5).text.trim()}`)
            editor.selection = new vscode.Selection(5, 6, 5, 6)
            await at(5)
            vscode.commands.executeCommand('editor.action.quickFix')
            await sleep(1500)
            await shot('actions')
            await vscode.commands.executeCommand('hideCodeActionWidget')
            await vscode.commands.executeCommand('workbench.action.revertAndCloseActiveEditor')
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
