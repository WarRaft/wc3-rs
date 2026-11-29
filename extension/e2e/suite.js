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
const CURRENT = ['models']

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
        {name: 'models', run: async () => {
            log('a model (.mdx) opened as its text, MDL, highlighted; a change saved as the model; converted to .mdl and back; an error at its line')
            const file = path.join(root, 'Footman.mdx')
            fs.copyFileSync('/Volumes/TrascendSSD/Work/War3.mpq/extract/Units/Human/Footman/Footman.mdx', file)
            const was = fs.readFileSync(file)
            await vscode.commands.executeCommand('vscode.open', vscode.Uri.file(file))
            const doc = await until(() => vscode.window.activeTextEditor?.document.uri.scheme === api.OBJECTS_SCHEME && vscode.window.activeTextEditor.document, 'the text shown', 60000)
            check(doc.languageId === 'mdx' && doc.getText().startsWith('Version {'), `shown as MDL (${doc.languageId}), ${doc.lineCount} lines`)
            const tokens = await until(async () => (await vscode.commands.executeCommand('vscode.provideDocumentSemanticTokens', doc.uri))?.data?.length, 'highlighted', 30000)
            check(tokens > 1000, `highlighted: ${tokens / 5} tokens`)
            await shot('model-text')
            // Saved untouched: the same bytes.
            const blend = doc.getText().split('\n').findIndex(l => l.includes('BlendTime'))
            const edit = new vscode.WorkspaceEdit()
            edit.replace(doc.uri, doc.lineAt(blend).range, '\tBlendTime 300,')
            await vscode.workspace.applyEdit(edit)
            await doc.save()
            const saved = fs.readFileSync(file)
            check(!saved.equals(was) && saved.length === was.length, `saved as the model: ${saved.length} bytes`)
            // An error: at its line, and nothing saved.
            const bad = new vscode.WorkspaceEdit()
            bad.replace(doc.uri, doc.lineAt(blend).range, '\tBlendTim 300,')
            await vscode.workspace.applyEdit(bad)
            const errors = await until(() => vscode.languages.getDiagnostics(doc.uri).filter(d => d.severity === vscode.DiagnosticSeverity.Error).length && vscode.languages.getDiagnostics(doc.uri), 'the error said', 30000)
            check(errors[0].range.start.line === blend, `the error at line ${errors[0].range.start.line + 1}: ${errors[0].message}`)
            await shot('model-error')
            await vscode.commands.executeCommand('undo')
            await doc.save()
            // Both ways.
            const mdl = await vscode.commands.executeCommand('wc3.model.convert', vscode.Uri.file(file))
            check(mdl === file.replace(/\.mdx$/, '.mdl') && fs.readFileSync(mdl, 'utf8').includes('BlendTime 300'), `written as ${path.basename(mdl ?? '')}`)
            const text = await vscode.workspace.openTextDocument(vscode.Uri.file(mdl))
            await vscode.window.showTextDocument(text)
            check(text.languageId === 'mdl', `the .mdl a language of its own: ${text.languageId}`)
            const back = path.join(root, 'Footman2.mdx')
            await vscode.commands.executeCommand('wc3.model.convert', {uri: vscode.Uri.file(mdl).toString(), to: back})
            check(fs.readFileSync(back).equals(fs.readFileSync(file)), 'the .mdl back to the same .mdx')
            await shot('model-mdl')
            await vscode.commands.executeCommand('workbench.action.closeAllEditors')
            for (const f of [file, mdl, back]) fs.rmSync(f, {force: true})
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
