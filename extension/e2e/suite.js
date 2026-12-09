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
const CURRENT = ['objectFilters']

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
        {name: 'objectFilters', editor: true, run: async () => {
            log('the object editor\'s list filtered by melee, campaign, heroes, buildings and race, shown as icons')
            await we.panel.webview.postMessage({type: 'object', action: 'open'})
            await we.panel.webview.postMessage({type: 'object', action: 'kind', k: 0})
            const all = await until(() => we.objects?.kind === 0 && we.objects.count > 0 && we.objects.filters.length && we.objects, 'the units listed')
            check(all.filters.join() === 'mode:Melee,mode:Campaign,what:Heroes,what:Buildings,race:human,race:orc,race:undead,race:nightelf,race:naga,race:neutral', `the units' filters: ${all.filters.join(', ')}`)
            const press = async token => {
                const was = we.objects
                await we.panel.webview.postMessage({type: 'object', action: 'filter', token})
                return until(() => we.objects !== was && we.objects, `${token} pressed`)
            }
            const orc = await press('race:orc')
            check(orc.shown > 0 && orc.shown < all.shown && orc.groups.every(g => g.split(' · ').includes('Orc')), `Orc: ${orc.shown} of ${all.shown}, ${orc.groups.join(' | ')}`)
            const heroes = await press('what:Heroes')
            check(heroes.shown > 0 && heroes.shown < orc.shown && heroes.groups.every(g => g.endsWith('Orc · Heroes')), `Orc heroes: ${heroes.shown}, ${heroes.groups.join(' | ')}`)
            const melee = await press('mode:Melee')
            check(melee.shown > 0 && melee.shown < heroes.shown && melee.groups.every(g => g.endsWith('Melee · Orc · Heroes')), `melee Orc heroes (the map's own too): ${melee.shown}: ${melee.groups.join(' | ')}`)
            const both = await press('race:human')
            check(both.shown > melee.shown && both.groups.some(g => g.endsWith('Human · Heroes')) && both.groups.every(g => /Melee · (Human|Orc) · Heroes$/.test(g)), `Human or Orc: ${both.groups.join(' | ')}`)
            await we.panel.webview.postMessage({type: 'object', action: 'view'})
            const icons = await until(() => we.objects?.iconView && we.objects.listIcons >= both.shown && we.objects, 'the icons drawn', 30000)
            check(icons.shown === both.shown, `as icons: ${icons.listIcons} drawn of ${icons.shown}`)
            await sleep(500)
            await shot('object-filters-icons')
            for (const t of ['race:human', 'race:orc', 'what:Heroes', 'mode:Melee']) await press(t)
            await until(() => we.objects?.shown === all.shown && we.objects.only.length === 0, 'every one again')
            const units = await press('what:Buildings')
            check(units.groups.every(g => g.endsWith('· Buildings')), `buildings: ${units.shown}`)
            await shot('object-buildings-icons')
            check(true, 'the places\' filters and the view on a line, the races under it')
            await we.panel.webview.postMessage({type: 'object', action: 'view'})
            await until(() => we.objects && !we.objects.iconView, 'names again')
            // A model field's eye: the model in the model viewer.
            await we.panel.webview.postMessage({type: 'object', action: 'pick', id: 'Obla'})
            const blade = await until(() => we.objects?.picked?.id === 'Obla' && we.objects.controls.models > 0 && we.objects, 'the Blademaster\'s fields')
            check(blade.controls.models >= 1, `model fields with an eye: ${blade.controls.models}`)
            await we.panel.webview.postMessage({type: 'object', action: 'model', field: 'umdl'})
            await until(() => we.openedModel, 'a model asked for')
            check(/HeroBladeMaster\.mdx$/i.test(we.openedModel), `the model asked for: ${we.openedModel}`)
            const tab = await until(() => vscode.window.tabGroups.all.flatMap(g => g.tabs).find(t => t.input?.viewType?.endsWith('wc3.model')), 'the model viewer opened', 30000)
            check(/HeroBladeMaster\.mdx/i.test(tab.input.uri.path), `the model viewer on ${tab.input.uri.path}`)
            await sleep(3000)
            await shot('object-model-viewer')
            await vscode.commands.executeCommand('workbench.action.closeActiveEditor')
            await we.panel.webview.postMessage({type: 'object', action: 'close'})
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
