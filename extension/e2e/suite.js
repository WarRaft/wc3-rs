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
const CURRENT = ['fold-complete']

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
        {name: 'fold-complete', run: async () => {
            log('blocks fold (the closer shown); names complete: the game\'s natives, the function\'s locals, keywords, with docs')
            const file = path.join(root, 'triggers', 'Setup.j')
            fs.writeFileSync(file, [
                'library Folds',
                '    function Long takes integer count returns nothing',
                '        local real angle = 0',
                '        if count > 0 then',
                '            set angle = 1',
                '            set angle = 2',
                '        else',
                '            set angle = 3',
                '        endif',
                '        set angle = ',
                '    endfunction',
                'endlibrary',
                'function InitTrig_Setup takes nothing returns nothing',
                'endfunction',
                '',
            ].join('\n'))
            const doc = await vscode.workspace.openTextDocument(vscode.Uri.file(file))
            const editor = await vscode.window.showTextDocument(doc)
            const folds = await until(async () => {
                const got = await vscode.commands.executeCommand('vscode.executeFoldingRangeProvider', doc.uri)
                return got?.length ? got : null
            }, 'the folding ranges of Setup.j')
            const has = (a, b) => folds.some(f => f.start === a && f.end === b)
            check(has(0, 10), 'library Folds folds to the line before endlibrary')
            check(has(1, 9), 'function Long folds to the line before endfunction')
            check(has(3, 5) && has(6, 7), 'the if folds to its else, the else to its endif')
            const at = new vscode.Position(9, 20)
            const list = await vscode.commands.executeCommand('vscode.executeCompletionItemProvider', doc.uri, at, undefined, 400)
            const label = i => typeof i.label === 'string' ? i.label : i.label.label
            const item = name => list.items.find(i => label(i) === name)
            check(!!item('DisplayTextToPlayer') && /native DisplayTextToPlayer\s+takes/.test(item('DisplayTextToPlayer').detail), `a native with its declaration: ${item('DisplayTextToPlayer')?.detail}`)
            check(!!item('angle') && !!item('count') && !!item('Long'), 'the local, the parameter, the function')
            check(!!item('endfunction'), 'a keyword')
            // Docs come when an item's chosen: resolved up to GetUnitX.
            const nth = list.items.findIndex(i => label(i) === 'GetUnitX')
            const resolved = await vscode.commands.executeCommand('vscode.executeCompletionItemProvider', doc.uri, at, undefined, nth + 1)
            const docs = resolved.items.find(i => label(i) === 'GetUnitX')?.documentation
            check(!!docs && /warraft\.org/.test(docs.value ?? docs), `GetUnitX's docs, the site's link in them`)
            await vscode.commands.executeCommand('editor.foldAll')
            await vscode.commands.executeCommand('editor.unfold', {selectionLines: [0, 1]})
            editor.selection = new vscode.Selection(at, at)
            await vscode.commands.executeCommand('type', {text: 'GetUnitX'.slice(0, 6)})
            await sleep(1500)
            await shot('fold-complete')
            await vscode.commands.executeCommand('hideSuggestWidget')
            await vscode.commands.executeCommand('undo')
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
