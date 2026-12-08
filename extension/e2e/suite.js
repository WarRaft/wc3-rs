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
const CURRENT = ['made']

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
        {name: 'made', run: async () => {
            log('what the build makes, in the code: errors (a function, main\'s line), lenses, the build\'s shown, compared')
            const file = path.join(root, 'src', 'made.j')
            const lines = ['function InitCustomTeams takes nothing returns nothing', 'endfunction', 'function main takes nothing returns nothing', '    call InitBlizzard()', '    call DoNotSaveReplay()', 'endfunction', '']
            fs.mkdirSync(path.dirname(file), {recursive: true})
            fs.writeFileSync(file, lines.join('\n'))
            const doc = await vscode.workspace.openTextDocument(vscode.Uri.file(file))
            await vscode.window.showTextDocument(doc)
            const said = await until(() => {
                const found = vscode.languages.getDiagnostics(doc.uri).filter(d => d.code === 'made-by-build' || d.code?.value === 'made-by-build')
                return found.length >= 2 ? found : null
            }, 'made-by-build said', 30000)
            check(said.map(d => d.range.start.line).join(',') === '0,3' && said.every(d => d.severity === vscode.DiagnosticSeverity.Error), `errors at lines ${said.map(d => d.range.start.line + 1).join(', ')}: ${said.map(d => d.message).join(' | ')}`)
            const lenses = await until(async () => {
                const got = await vscode.commands.executeCommand('vscode.executeCodeLensProvider', doc.uri)
                const made = (got || []).filter(l => /wc3\.(showMade|compareMade)/.test(l.command?.command))
                return made.length === 4 ? made : null
            }, 'four lenses (show, compare on InitCustomTeams and main)')
            check(lenses.map(l => l.range.start.line).join(',') === '0,0,2,2', `lenses: ${lenses.map(l => `${l.range.start.line + 1} ${l.command.title}`).join(' | ')}`)
            await vscode.commands.executeCommand(lenses[0].command.command, ...lenses[0].command.arguments)
            const shown = await until(() => vscode.window.visibleTextEditors.find(e => e.document.uri.scheme === 'wc3made'), 'the build\'s InitCustomTeams shown')
            const text = await until(() => shown.document.getText().includes('function InitCustomTeams') && shown.document.getText(), 'its text')
            check(text.startsWith('function InitCustomTeams takes nothing returns nothing'), `the build's: ${text.split('\n').slice(0, 2).join(' / ')}`)
            const highlighted = async d => until(async () => (await vscode.commands.executeCommand('vscode.provideDocumentSemanticTokens', d.uri))?.data.length > 0, `${d.uri.toString()} highlighted`)
            await highlighted(shown.document)
            check(vscode.languages.getDiagnostics(shown.document.uri).length === 0, 'the build\'s highlighted, no problems said')
            await sleep(1000)
            await shot('made-show')
            await vscode.commands.executeCommand('workbench.action.closeAllEditors')
            const compare = lenses.find(l => l.command.command === 'wc3.compareMade' && l.range.start.line === 2)
            await vscode.commands.executeCommand(compare.command.command, ...compare.command.arguments)
            const left = await until(() => vscode.workspace.textDocuments.find(d => d.uri.scheme === 'wc3made' && d.uri.fragment === 'clean main' && d.getText().length > 0), 'the file without what the build makes of main')
            const want = [...lines.slice(0, 3), ...lines.slice(4)].join('\n')
            check(left.getText() === want, `without main's (the rest as it is): ${JSON.stringify(left.getText())}`)
            await highlighted(left)
            await sleep(1500)
            await shot('made-compare')
            await vscode.commands.executeCommand('workbench.action.closeAllEditors')
            fs.rmSync(file)
        }},
        {name: 'natives-library', run: async () => {
            log('the game\'s natives named in the code: function.defaultLibrary, in JASS and Lua')
            const files = {'lib.j': ['function L takes nothing returns real', '    call L()', '    return GetUnitX(null)', 'endfunction', ''], 'lib.lua': ['L()', 'GetUnitX(nil)', '']}
            for (const [name, lines] of Object.entries(files)) {
                const file = path.join(root, 'src', name)
                fs.mkdirSync(path.dirname(file), {recursive: true})
                fs.writeFileSync(file, lines.join('\n'))
                const doc = await vscode.workspace.openTextDocument(vscode.Uri.file(file))
                await vscode.window.showTextDocument(doc)
                const legend = await until(() => vscode.commands.executeCommand('vscode.provideDocumentSemanticTokensLegend', doc.uri), 'the legend')
                const library = 1 << legend.tokenModifiers.indexOf('defaultLibrary')
                const at = lines.findIndex(l => l.includes('GetUnitX'))
                const col = lines[at].indexOf('GetUnitX')
                const own = lines.findIndex(l => /\bL\(/.test(l))
                const mods = (data, line, c) => {
                    let [l, ch] = [0, 0]
                    for (let i = 0; i < data.length; i += 5) {
                        if (data[i] > 0) ch = 0
                        l += data[i]
                        ch += data[i + 1]
                        if (l === line && ch === c) return data[i + 4]
                    }
                    return null
                }
                const got = await until(async () => {
                    const t = await vscode.commands.executeCommand('vscode.provideDocumentSemanticTokens', doc.uri)
                    const m = t && mods(t.data, at, col)
                    return m !== null && (m & library) ? t : null
                }, `${name}: GetUnitX the default library`, 30000)
                check(true, `${name}: GetUnitX is function.defaultLibrary`)
                const mine = mods(got.data, own, lines[own].indexOf('L('))
                check(mine !== null && !(mine & library), `${name}: L (the code's own) isn't`)
                await vscode.commands.executeCommand('workbench.action.closeAllEditors')
                fs.rmSync(file)
            }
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
