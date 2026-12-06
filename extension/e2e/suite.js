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
const CURRENT = ['markup']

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
        {name: 'markup', run: async () => {
            log("A text's markup: War3MapSKIN.txt read as BNI (any case), its color code picked, |r and %d highlighted, its link opened, a link's // not a comment")
            const file = path.join(root, 'markup', 'War3MapSKIN.txt')
            fs.mkdirSync(path.dirname(file), {recursive: true})
            fs.writeFileSync(file, '[FrameDef]\nRESOURCE_UBERTIP_UPKEEP=Полная информация о карте на сайте: |cffffcc00http://xgm.ru/forum|r\nGOLD=Получено %d золота\n')
            const uri = vscode.Uri.file(file)
            const doc = await vscode.workspace.openTextDocument(uri)
            await vscode.window.showTextDocument(doc)
            // Named in any case: BNI by the extension (bni-names.js).
            const bni = await until(() => vscode.workspace.textDocuments.find(d => d.uri.toString() === uri.toString() && d.languageId === 'bni'), `read as BNI (${doc.languageId})`)
            await vscode.window.showTextDocument(bni)
            check(true, 'its language: bni')
            const legend = await vscode.commands.executeCommand('vscode.provideDocumentSemanticTokensLegend', uri)
            const tokens = await until(async () => {
                const t = await vscode.commands.executeCommand('vscode.provideDocumentSemanticTokens', uri)
                return t?.data.length ? t : null
            }, 'its tokens', 60000)
            // Decoded: line, character, length, type.
            const decoded = []
            for (let i = 0, line = 0, ch = 0; i < tokens.data.length; i += 5) {
                line += tokens.data[i]
                ch = tokens.data[i] ? tokens.data[i + 1] : ch + tokens.data[i + 1]
                decoded.push([line, ch, tokens.data[i + 2], legend.tokenTypes[tokens.data[i + 3]]])
            }
            const at = (line, text) => decoded.find(([l, c]) => l === line && c === bni.lineAt(line).text.indexOf(text))
            check(at(1, '|cffffcc00')?.[3] === 'keyword' && at(1, '|r')?.[3] === 'keyword', `|cffffcc00 and |r keywords (${JSON.stringify([at(1, '|cffffcc00'), at(1, '|r')])})`)
            check(at(2, '%d')?.[3] === 'parameter', `%d a parameter (${JSON.stringify(at(2, '%d'))})`)
            const colors = await vscode.commands.executeCommand('vscode.executeDocumentColorProvider', uri)
            const c = colors?.[0]
            check(colors?.length === 1 && Math.round(c.color.red * 255) === 255 && Math.round(c.color.green * 255) === 204 && c.color.blue === 0, `the color picked: ${JSON.stringify(colors)}`)
            const presented = await vscode.commands.executeCommand('vscode.executeColorPresentationProvider', new vscode.Color(1, 0, 0, 1), {uri, range: c.range})
            check(presented?.[0]?.label === '|cffff0000', `written back as a color code: ${presented?.[0]?.label}`)
            const links = await vscode.commands.executeCommand('vscode.executeLinkProvider', uri)
            check(links.some(l => l.target?.toString() === 'http://xgm.ru/forum'), `the link opens: ${links.map(l => l.target?.toString()).join(', ')}`)
            await sleep(1500)
            const said = vscode.languages.getDiagnostics(uri)
            check(!said.some(d => /'\/\/'/.test(d.message)), `a link's // no comment${said.length ? ` (${said.map(d => d.message).join('; ')})` : ''}`)
            await shot('markup')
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
