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
const CURRENT = ['settings']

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
        {name: 'settings', run: async () => {
            log('Project Settings: every setting with its help; Test Map ready with the 1.26a folder (wc3-run); a change on the page written into the text, the text typed followed by the page; another version refused')
            const me = await vscode.commands.executeCommand('wc3.projectSettings', manifest)
            check(!!me && api.settingsPages.get(manifest.fsPath) === me, 'the page open, of the project')
            await until(() => me.state().test, 'Test Map\'s state asked for', 30000)
            const st = me.state()
            check(st.sections.map(s => s.name).join(',') === 'project,map,code,build,test,features,graphics,icons', `the sections: ${st.sections.map(s => s.name)}`)
            check(st.sections.every(s => s.help && s.keys.every(k => k.help)), 'each section and setting with its help')
            check(st.values.find(v => v.name === 'build').places.length === 2, 'the two builds read')
            log(`  Test Map: ${JSON.stringify(st.test)}`)
            check(st.test.version === '1.26.0.6401' && !!st.test.launch, `ready: ${st.test.error ?? st.test.launch}`)
            check(st.test.runner === 'wc3-run', `run by wc3-run: ${st.test.runner}`)
            await sleep(1500)
            await shot('settings')
            // A change on the page: into the text, not saved.
            const doc = await vscode.workspace.openTextDocument(manifest)
            await me.receive({type: 'set', section: 'test', index: 0, key: 'window', values: ['1']})
            check(doc.getText().endsWith('[test]\nwindow=1\n') && doc.isDirty, `[test] window=1 added, the file dirty: ${JSON.stringify(doc.getText().slice(-40))}`)
            await me.receive({type: 'set', section: 'build', index: 1, key: 'uglify', values: []})
            check(!doc.getText().includes('uglify'), 'release\'s uglify taken out')
            // The text typed: the page follows.
            const e = new vscode.WorkspaceEdit()
            e.replace(manifest, doc.lineAt(doc.lineCount - 2).range, 'window=0')
            await vscode.workspace.applyEdit(e)
            check(me.state().values.find(v => v.name === 'test').places[0].window[0] === '0', 'the page follows the text')
            // Another version: said, not run.
            const other = path.join(path.dirname(root), 'game-1.27')
            fs.mkdirSync(other, {recursive: true})
            fs.writeFileSync(path.join(other, 'War3.exe'), '')
            const v = Buffer.alloc(40)
            v.set([0xBD, 0x04, 0xEF, 0xFE], 8)
            v.writeUInt32LE(1 << 16 | 27, 16)
            v.writeUInt32LE(52240, 20)
            fs.writeFileSync(path.join(other, 'Game.dll'), v)
            const said = (await require(path.join(__dirname, '..', 'project-settings')).settingsOf(binary(), root, `[project]\ngame=${JSON.stringify(other)}\n`)).test
            check(/Game\.dll 1\.27\.0\.52240; Test Map runs Warcraft III 1\.26a/.test(said.error ?? ''), `1.27 refused: ${said.error}`)
            await vscode.window.showTextDocument(doc)
            await vscode.commands.executeCommand('workbench.action.files.revert')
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
