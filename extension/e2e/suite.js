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
const CURRENT = ['random-doodads', 'theme-colors']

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
        {name: 'theme-colors', run: async () => {
            log("the trigger editor's token colors as VS Code's: a semantic rule of the user's counts only with semantic highlighting on (the setting, the user's enabled, the theme's own)")
            const config = vscode.workspace.getConfiguration()
            const set = (k, v) => config.update(k, v, vscode.ConfigurationTarget.Global)
            await set('editor.semanticTokenColorCustomizations', {rules: {variable: '#abcdef'}})
            const has = () => api.themeTokenCss().includes('#abcdef')
            await set('workbench.colorTheme', 'Default Dark+')
            check(has(), 'Dark+ (semantic highlighting on, through its include): the rule counts')
            await set('editor.semanticHighlighting.enabled', false)
            check(!has(), 'semantic highlighting off by the setting: it doesn\'t')
            await set('editor.semanticHighlighting.enabled', undefined)
            // A .tmTheme theme (the tests' own), which doesn't ask for semantic colors.
            await set('workbench.colorTheme', 'E2E Plist')
            let css = api.themeTokenCss()
            check(/tok-function \{ color: #ff1100/.test(css) && /tok-comment \{ color: #00ee22/.test(css), 'the .tmTheme theme\'s colors read')
            check(!has(), "a theme that doesn't ask for semantic colors: the rule doesn't count")
            await set('editor.semanticTokenColorCustomizations', {rules: {variable: '#abcdef'}, enabled: true})
            check(has(), "with the user's enabled: it counts")
            // A JSON theme whose tokenColors is a .tmTheme file, its own semantic rule off with it.
            await set('editor.semanticTokenColorCustomizations', undefined)
            await set('workbench.colorTheme', 'E2E Json')
            css = api.themeTokenCss()
            check(/tok-function \{ color: #ff1100/.test(css) && !css.includes('#123123'), "a JSON theme's tokenColors from a .tmTheme; its semantic rule off")
            for (const k of ['editor.semanticTokenColorCustomizations', 'workbench.colorTheme']) await set(k, undefined)
        }},
        {name: 'random-doodads', editor: true, run: async () => {
            log("the doodad palette's Random Rotation and Random Scale: a doodad placed three times, each facing and sized by chance within its type's bounds")
            await we.panel.webview.postMessage({type: 'look', x: 40, y: 40, distance: 12, horizontal: 0, vertical: -1.5})
            await we.panel.webview.postMessage({type: 'tool', tool: 'place'})
            await sleep(300)
            for (const x of [-0.3, 0, 0.3]) {
                we.state = undefined
                // Bit 0 rotation, scale 1 (symmetric): 1 | 1 << 1.
                await we.panel.webview.postMessage({type: 'place', kind: 0, id: 'AOhs', player: 0, random: 3, x, y: 0})
                await until(() => we.state?.undo && we.state.dirty, 'placed')
            }
            // The last placed picked (the newest of war3map.doo), the two before it by their numbers.
            we.picked = undefined
            await we.panel.webview.postMessage({type: 'click', x: 0.3, y: 0})
            const last = await until(() => we.picked !== undefined && we.picked, 'picked')
            check(/\(AOhs\)/.test(last), `picked: ${last}`)
            const n = Number(/#(\d+)/.exec(last)[1])
            await we.panel.webview.postMessage({type: 'tool', tool: 'select'})
            const seen = []
            for (const index of [n - 2, n - 1, n]) {
                we.thing = undefined
                await we.panel.webview.postMessage({type: 'select', file: 0, index})
                const f = await until(() => we.thing?.fields?.length && new Map(we.thing.fields), `doodad #${index}'s fields`)
                seen.push([f.get('facing'), f.get('scale_x'), f.get('scale_z')])
            }
            log(`placed: ${JSON.stringify(seen)}`)
            check(seen.every(([, x, z]) => x >= 0.8 && x <= 1.2 && x === z), 'each scaled alike all ways, within 0.8 to 1.2')
            check(new Set(seen.map(([a]) => a)).size > 1, 'facing by chance: not all alike')
            await shot('random-doodads')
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
