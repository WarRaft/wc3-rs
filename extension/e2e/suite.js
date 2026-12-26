/**
 * The tests in the editor, run by `run.js` in a VS Code of its own: the
 * World Editor driven as a user would (the page's messages through the
 * extension's `test` export), each step checked and written to `log.txt`.
 * Only the work in hand has steps: a step goes when its work is done.
 */
const vscode = require('vscode')
const fs = require('fs')
const path = require('path')
const os = require('os')

/**
 * The steps of the work in hand (`node e2e/run.js current`); `all` runs
 * every step.
 */
const CURRENT = ['keys', 'lift-and-grid', 'texture-again', 'ramps', 'strokes', 'custom-only', 'stands', 'transitions', 'agent-tools', 'shadows', 'game-log', 'variations', 'own-model', 'select-ground']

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
        // On a map of our own ("Special doodads" of docs/world-editor.md): a cave, a
        // ruined floor put by the commands, the cliffs around.
        {name: 'caves-and-brush', editor: true, run: async () => {
            log('Special doodads drawn as pieces of the terrain; the brush drawn as the squares it takes; Ctrl+6 its size 12')
            const page = m => we.panel.webview.postMessage(m)
            const look = (x, y, distance, vertical = -1, horizontal = 0) => page({type: 'look', x, y, distance, vertical, horizontal})
            look(16, 15, 14)
            await sleep(2000)
            await shot('caves')
            look(15.5, 17, 7, -0.5)
            await sleep(1000)
            await shot('cave-near')
            page({type: 'key', key: 'KeyT', code: 'KeyT', ms: 1})
            await until(() => we.toolAt?.terrainWindow, 'the terrain window')
            page({type: 'mouse', events: [['click', 0, 0]], on: '#terrain-panel [data-tool="texture"]'})
            await until(() => we.tool === 'texture', 'the texture brush')
            look(16, 10, 22, -1.2)
            await sleep(500)
            const keys = require(path.join(__dirname, '..', 'package.json')).contributes.keybindings.filter(k => k.command === 'wc3.editor.key' && /^Ctrl\+\d$/.test(k.args.key))
            check(keys.map(k => k.key).join() === 'ctrl+1,ctrl+2,ctrl+3,ctrl+4,ctrl+5,ctrl+6', 'Ctrl+1 to 6: the six sizes')
            for (const k of [keys[0], keys[4], keys[5]]) {
                await vscode.commands.executeCommand('wc3.editor.key', k.args)
                await sleep(300)
                page({type: 'hover', x: 0.03, y: -0.1})
                await sleep(500)
                await shot(`brush-${k.args.key}`)
            }
        }},
        {name: 'mask-brush', editor: true, run: async () => {
            log('A brush shape drawn by cells: a row painted, laid as a line; kept with a brush saved')
            const page = m => we.panel.webview.postMessage(m)
            const file = path.join(root, 'brushes.bni')
            // (Between two rows of corners: on one, a hair decides which the row takes.)
            page({type: 'look', x: 48, y: 47.5, distance: 30, vertical: -1.57, horizontal: 0})
            await sleep(1200)
            page({type: 'key', key: 'KeyT', code: 'KeyT', ms: 1})
            await until(() => we.toolAt?.terrainWindow && we.toolAt.palette, 'the terrain window')
            page({type: 'mouse', events: [['click', 0, 0]], on: '#terrain-panel [data-tool="raise"]'})
            await until(() => we.tool === 'raise', 'Raise')
            page({type: 'mouse', events: [['click', 0, 0]], on: '#terrain-sizes [data-size="8"]'})
            page({type: 'mouse', events: [['click', 0, 0]], on: '#brush-shapes [data-shape="mask"]'})
            await until(() => we.toolAt?.shape === 'mask' && we.toolAt.size === 8, `drawn, 8: ${JSON.stringify(we.toolAt)}`)
            // Cleared, then the middle row painted by a drag (8 cells: row 4 from the north).
            page({type: 'mouse', events: [['click', 0, 0]], on: '#mask-clear'})
            page({type: 'mouse', events: [['mousedown', -0.95, 0.1], ['mousemove', 0, 0.1], ['mousemove', 0.95, 0.1], ['mouseup', 0.95, 0.1]], on: '#mask-grid'})
            await sleep(500)
            await shot('mask-drawn')
            // Laid once at the middle: the row raised, above and below not.
            // Cells from the middle: along the row, then 3 north and south (the brush 8 across: a row a cell).
            const around = [[0, 0.5], [2.5, 0.5], [-2.5, 0.5], [0, 3], [0, -3], [2.5, 3], [-2.5, -3]]
            const heights = async () => {
                we.heights = undefined
                page({type: 'heights', around})
                return until(() => we.heights, 'the heights')
            }
            const before = await heights()
            page({type: 'mouse', events: [['mousedown', 0, 0], ['mouseup', 0, 0]]})
            await sleep(1200)
            const after = await heights()
            const up = after.map((h, i) => h - before[i])
            log(`  raised by ${up.map(d => d.toFixed(2)).join(' ')}`)
            check(up[0] > 0.05 && up[1] > 0.05 && up[2] > 0.05, 'the row raised')
            check([3, 4, 5, 6].every(i => Math.abs(up[i]) < 0.01), 'north and south of it not')
            page({type: 'button', id: 'undo'})
            await sleep(500)
            // Saved: its rows in brushes.bni.
            try { fs.unlinkSync(file) } catch {}
            page({type: 'mouse', events: [['click', 0, 0]], on: '#brush-save'})
            await until(() => we.brushes?.length === 1, 'saved')
            const text = fs.readFileSync(file, 'utf8')
            log(text.split('\n').map(l => `  ${l}`).join('\n'))
            check(/\nshape=mask\nmask=(\.{8}\/){3}#{8}(\/\.{8}){4}\n/.test(text), 'its rows kept, the north first')
            page({type: 'mouse', events: [['click', 0, 0]], on: '#brush-list .group-row .group-op:last-child'})
            page({type: 'mouse', events: [['click', 0, 0]], on: '#brush-list .group-row .group-op:last-child'})
            await until(() => we.brushes.length === 0, 'deleted')
            fs.unlinkSync(file)
            page({type: 'mouse', events: [['click', 0, 0]], on: '#brush-shapes [data-shape="circle"]'})
            page({type: 'key', key: 'Escape', code: 'Escape', ms: 1})
        }},
        {name: 'terrain-window', editor: true, run: async () => {
            log('One terrain window as World Editor\'s: its tools by part, the pathing\'s kind of brush (sizes, shapes); a quick stroke laid all along the way')
            const page = m => we.panel.webview.postMessage(m)
            page({type: 'look', x: 48, y: 48, distance: 30, vertical: -1.5, horizontal: 0})
            await sleep(1200)
            page({type: 'key', key: 'KeyT', code: 'KeyT', ms: 1})
            await until(() => we.toolAt?.terrainWindow && we.toolAt.palette, `T: the terrain window: ${JSON.stringify(we.toolAt)}`)
            page({type: 'mouse', events: [['click', 0, 0]], on: '#terrain-panel [data-tool="raise"]'})
            await until(() => we.tool === 'raise', 'Raise in it')
            page({type: 'mouse', events: [['click', 0, 0]], on: '#terrain-sizes [data-size="3"]'})
            page({type: 'mouse', events: [['click', 0, 0]], on: '#brush-shapes [data-shape="square"]'})
            await until(() => we.toolAt?.size === 3 && we.toolAt.shape === 'square', `size 3, square: ${JSON.stringify(we.toolAt)}`)
            check(true, 'the window, Raise, size 3, square')
            await shot('terrain-window')
            // A quick stroke across the view: every point on the way raised.
            const xs = [-0.5, -0.3, -0.1, 0.1, 0.3, 0.5]
            const heights = async () => {
                we.heights = undefined
                page({type: 'heights', xs})
                return until(() => we.heights, 'the heights')
            }
            const before = await heights()
            page({type: 'mouse', events: [['mousedown', -0.6, 0], ['mousemove', 0.6, 0]]})
            await sleep(1500)
            page({type: 'mouse', events: [['mouseup', 0.6, 0]]})
            await sleep(1500)
            const after = await heights()
            log(`  before ${before.map(h => h?.toFixed(2)).join(' ')}`)
            log(`  after  ${after.map(h => h?.toFixed(2)).join(' ')}`)
            check(after.every((h, i) => h > before[i] + 0.05), 'raised all along the way')
            await shot('stroke-along')
            page({type: 'button', id: 'undo'})
            await sleep(800)
            const back = await heights()
            check(back.every((h, i) => Math.abs(h - before[i]) < 0.01), 'one undo')
            page({type: 'key', key: 'Escape', code: 'Escape', ms: 1})
        }},
        {name: 'hide-kinds', editor: true, run: async () => {
            log('Ctrl+D, O and Ctrl+U: doodads, destructables and units (items too) hidden and not picked, their pathing still drawn')
            const page = m => we.panel.webview.postMessage(m)
            const key = args => vscode.commands.executeCommand('wc3.editor.key', args)
            page({type: 'look', x: 48, y: 48, distance: 30, vertical: -1.2, horizontal: 0})
            await sleep(1500)
            await until(() => { page({type: 'drawnKinds'}); return we.drawnKinds?.drawn > 0 }, `things drawn: ${JSON.stringify(we.drawnKinds)}`)
            const all = we.drawnKinds.drawn
            await key({key: 'Ctrl+U'})
            await until(() => we.drawnKinds?.units === false, 'Ctrl+U: units hidden')
            const noUnits = we.drawnKinds.drawn
            await key({key: 'Ctrl+D'})
            await until(() => we.drawnKinds?.doodads === false, 'Ctrl+D: doodads hidden')
            const noDoodads = we.drawnKinds.drawn
            await key({key: 'O'})
            await until(() => we.drawnKinds?.destructables === false, 'O: destructables hidden')
            const none = we.drawnKinds.drawn
            log(`  drawn: ${all}, units hidden ${noUnits}, doodads too ${noDoodads}, destructables too ${none}`)
            // (A map may place no units: Diablo Tristram's.)
            check(all >= noUnits && noUnits > noDoodads && noDoodads > none, 'fewer drawn each time')
            // The pathing on: the doodads' still there.
            if (!we.drawnKinds.pathing) page({type: 'mouse', events: [['click', 0, 0]], on: '[data-show="pathing"]'})
            await until(() => we.drawnKinds?.pathing, 'the pathing shown')
            await sleep(800)
            await shot('hidden-pathing-kept')
            // A box over all of the view: nothing picked.
            page({type: 'tool', tool: 'select'})
            page({type: 'mouse', events: [['mousedown', -0.9, 0.9], ['mousemove', 0, 0], ['mousemove', 0.9, -0.9], ['mouseup', 0.9, -0.9]]})
            await sleep(800)
            check(!we.picked || !/\d+ (things|doodads|units)/.test(we.picked), `none picked: ${we.picked}`)
            // Placing a doodad shows them again.
            page({type: 'tool', tool: 'place'})
            await key({key: 'Space'})
            page({type: 'mouse', events: [['click', 0, 0]], on: '#tool-strip [data-tool="place"][data-kind="0"]'})
            await until(() => we.drawnKinds?.doodads === true, 'placing doodads shows them')
            // (Placing destructables, the tool's first kind here, may have shown them.)
            page({type: 'drawnKinds'})
            await sleep(300)
            if (we.drawnKinds.destructables === false) await key({key: 'O'})
            if (we.drawnKinds.units === false) await key({key: 'Ctrl+U'})
            await until(() => we.drawnKinds?.units === true && we.drawnKinds.drawn === all, `all drawn again: ${all} ${JSON.stringify(we.drawnKinds)}`)
            page({type: 'mouse', events: [['click', 0, 0]], on: '[data-show="pathing"]'})
            page({type: 'key', key: 'Escape', code: 'Escape', ms: 1})
            check(true, 'shown again')
        }},
        {name: 'tool-strip', editor: true, run: async () => {
            log('The tools on a strip under the bar (the cursor first, a button a kind to place), World Editor\'s keys, brushes saved beside wc3.bni and taken by their number keys')
            const page = m => we.panel.webview.postMessage(m)
            const key = code => page({type: 'key', key: code, code, ms: 1})
            const file = path.join(root, 'brushes.bni')
            page({type: 'look', x: 48, y: 48, distance: 30, vertical: -1.2, horizontal: 0})
            await sleep(1000)
            key('Space')
            await until(() => we.tool === 'select', 'Space: Select')
            // A kind to place by its button: its palette shown.
            page({type: 'mouse', events: [['click', 0, 0]], on: '#tool-strip [data-tool="place"][data-kind="3"]'})
            await until(() => we.toolAt?.tool === 'place' && we.toolAt.kind === 3 && we.toolAt.palette, `Items by their button, the palette shown: ${JSON.stringify(we.toolAt)}`)
            // World Editor's keys: D doodads, U units, T the terrain, R regions, M cameras.
            key('KeyD')
            await until(() => we.toolAt?.tool === 'place' && we.toolAt.kind === 0, 'D: doodads')
            key('KeyU')
            await until(() => we.toolAt?.tool === 'place' && we.toolAt.kind === 2, 'U: units')
            key('KeyR')
            await until(() => we.tool === 'regions', 'R: regions')
            key('KeyM')
            await until(() => we.tool === 'cameras', 'M: cameras')
            page({type: 'tool', tool: 'texture'})
            key('Space')
            await until(() => we.tool === 'select', 'Space: Select')
            key('KeyT')
            await until(() => we.tool === 'texture', 'T: the terrain\'s tool used last')
            await vscode.commands.executeCommand('wc3.editor.key', {key: 'Ctrl+4'})
            await until(() => we.toolAt?.size === 5, 'Ctrl+4: size 5')
            check(true, 'D U R M T Space, Ctrl+4')
            // Saved: the texture brush, then Footman (by the object editor's right click).
            try { fs.unlinkSync(file) } catch {}
            page({type: 'mouse', events: [['click', 0, 0]], on: '#brush-save'})
            await until(() => we.brushes?.length === 1, 'the texture brush saved')
            page({type: 'object', action: 'open'})
            page({type: 'object', action: 'kind', k: 0})
            // (Again until its list has it.)
            await until(() => {
                page({type: 'object', action: 'context', id: 'hfoo'})
                return we.toolAt?.tool === 'place' && we.toolAt.kind === 2
            }, 'Footman to the Place tool', 20000)
            page({type: 'mouse', events: [['click', 0, 0]], on: '#brush-save'})
            await until(() => we.brushes?.length === 2, 'Footman saved')
            page({type: 'object', action: 'close'})
            const text = fs.readFileSync(file, 'utf8')
            log(text.split('\n').map(l => `  ${l}`).join('\n'))
            check(!/^\[Texture/.test(text), 'named by its texture')
            check(/^\[.*5\]\ntool=texture\nsize=5\n/.test(text) && /\ntool=place\nkind=unit\nid=hfoo\nplayer=\d+\n/.test(text), 'brushes.bni: the sections alone')
            // Their number keys.
            key('Space')
            await until(() => we.tool === 'select', 'Space')
            key('Digit2')
            await until(() => we.toolAt?.tool === 'place' && we.toolAt.kind === 2, '2: Footman')
            await until(() => we.ghost?.model >= 0, 'its model under the mouse')
            key('Digit1')
            await until(() => we.tool === 'texture' && we.toolAt.size === 5, '1: the texture, size 5')
            check(true, 'taken by 1 and 2')
            await sleep(500)
            await shot('tool-strip')
            // Deleted by the bin, twice.
            for (let i = 0; i < 2; i++) {
                const n = we.brushes.length
                page({type: 'mouse', events: [['click', 0, 0]], on: '#brush-list .group-row .group-op:last-child'})
                page({type: 'mouse', events: [['click', 0, 0]], on: '#brush-list .group-row .group-op:last-child'})
                await until(() => we.brushes.length === n - 1, 'a brush deleted')
            }
            check(!fs.existsSync(file), 'none left: no file')
            key('Escape')
        }},
        {name: 'parameters', run: async () => {
            log('A native\'s declaration in columns (UjAPI\'s common.j: WC3_GAME its folder): its parameters shown as the cursor comes into the call, its description once')
            const file = path.join(root, 'triggers', 'params.j')
            fs.writeFileSync(file, '\n'.repeat(12) + 'function A takes nothing returns nothing\n    call EditBlackBorders(1.0, 2.0)\n    call HideOriginFrames(true)\nendfunction\n')
            const doc = await vscode.workspace.openTextDocument(file)
            const editor = await vscode.window.showTextDocument(doc)
            const put = (line, character) => { editor.selection = new vscode.Selection(line, character, line, character) }
            // Hovered at once, again and again, while the server loads and the site is asked.
            put(14, 14)
            for (let i = 0; i < 12; i++) {
                await vscode.commands.executeCommand('editor.action.showHover')
                await sleep(250)
            }
            await until(async () => (await vscode.commands.executeCommand('vscode.executeHoverProvider', doc.uri, new vscode.Position(14, 14))).some(h => h.contents.some(c => c.value.includes('native HideOriginFrames takes boolean'))), 'the native known', 60000)
            await shot('hover')
            const hovers = await vscode.commands.executeCommand('vscode.executeHoverProvider', doc.uri, new vscode.Position(14, 14))
            const said = hovers.flatMap(h => h.contents).map(c => c.value).join('\n~~\n')
            log(said.split('\n').map(l => `    ${l}`).join('\n'))
            check(said.split('native HideOriginFrames').length === 2 && !said.includes('EnableUIAutoPosition'), 'described once, by its own')
            // By the keyboard into the call: its second argument.
            await vscode.commands.executeCommand('editor.action.hideHover')
            put(13, 24)
            await sleep(600)
            await vscode.commands.executeCommand('cursorMove', {to: 'right', by: 'character', value: 8})
            await sleep(900)
            await shot('second-argument')
            const help = await vscode.commands.executeCommand('vscode.executeSignatureHelpProvider', doc.uri, new vscode.Position(13, 32))
            check(help.signatures[0].label === 'native EditBlackBorders takes real upperHeight, real bottomHeight returns nothing' && help.activeParameter === 1, 'the second argument\'s')
            await vscode.commands.executeCommand('workbench.action.closeAllEditors')
            fs.rmSync(file)
        }},
        {name: 'extract-triggers', run: async () => {
            log('Extract Triggers: the map\'s triggers into a project\'s code as JASS (a window says where, what goes away), war3map.wtg and war3map.wct away, and the project builds')
            const dir = path.join(root, 'extract')
            fs.rmSync(dir, {recursive: true, force: true})
            fs.mkdirSync(path.join(dir, 'root'), {recursive: true})
            // The map as a folder (a root of files), as Extract wants it.
            const copy = async rel => {
                for (const [name, type] of await vscode.workspace.fs.readDirectory(vscode.Uri.file(path.join(map, rel)).with({scheme: 'wc3map'}))) {
                    const r = path.join(rel, name)
                    if (type === vscode.FileType.Directory) await copy(r)
                    else {
                        fs.mkdirSync(path.join(dir, 'root', rel), {recursive: true})
                        fs.writeFileSync(path.join(dir, 'root', r), await vscode.workspace.fs.readFile(vscode.Uri.file(path.join(map, r)).with({scheme: 'wc3map'})))
                    }
                }
            }
            await copy('')
            const game = /game=(.*)/.exec(fs.readFileSync(manifest.fsPath, 'utf8'))[1]
            fs.writeFileSync(path.join(dir, 'wc3.bni'), `[project]\ngame=${game}\n\n[map]\nroot=root\n\n[code]\n\n[build]\nout=build/map.w3x\n`)
            const wtg = path.join(dir, 'root', 'war3map.wtg')
            await vscode.window.showTextDocument(await vscode.workspace.openTextDocument(vscode.Uri.file(wtg).with({scheme: api.OBJECTS_SCHEME})))
            // The window: shown, then closed (nothing done).
            const asked = vscode.commands.executeCommand('wc3.wtg.extract')
            await until(() => vscode.window.tabGroups.activeTabGroup.activeTab?.label === 'Extract Triggers', 'the window shown')
            await shot('extract-window')
            await vscode.commands.executeCommand('workbench.action.closeActiveEditor')
            check(await asked === undefined && fs.existsSync(wtg), 'closed: nothing done')
            await until(() => api.loadingBadges.ready(), 'the project loaded', 120000)
            log('  extracting')
            const done = await vscode.commands.executeCommand('wc3.wtg.extract', undefined, {yes: true, jass: true})
            check(done?.to === path.join(dir, 'triggers'), `extracted to triggers/ (${done?.files.length} files)`)
            check(done.files.includes('_triggers.j') && done.files.filter(f => f.endsWith('.j')).length > 2, 'a .j of each trigger and _triggers.j')
            check(!fs.existsSync(wtg) && !fs.existsSync(path.join(dir, 'root', 'war3map.wct')), 'war3map.wtg and war3map.wct gone')
            check(/^sources=triggers$/m.test(fs.readFileSync(path.join(dir, 'wc3.bni'), 'utf8')), 'sources=triggers added under [code]')
            const built = await new Promise(resolve => require('child_process').execFile(binary(), ['build', '--project', path.join(dir, 'wc3.bni')], (e, so, se) => resolve({code: e ? e.code ?? 1 : 0, out: so + se})))
            log(built.out.trim().split('\n').slice(-6).map(l => `    ${l}`).join('\n'))
            check(built.code === 0 && fs.existsSync(path.join(dir, 'build', 'map.w3x')), 'the project builds')
        }},
        {name: 'piece-outline', run: async () => {
            log('A trigger\'s code open on its own (a piece of the custom script): its outline at once, however big the script (it once looked for the piece for every name)')
            const file = vscode.Uri.file(path.join(map, 'war3map.wct')).with({scheme: api.OBJECTS_SCHEME})
            // Asked once the server has read all: VS Code keeps an outline, an empty one too, till the text's changed.
            await until(() => api.loadingBadges.ready(), 'the project loaded', 120000)
            const script = await vscode.workspace.openTextDocument(file)
            await vscode.workspace.openTextDocument(vscode.Uri.file(path.join(map, 'war3map.wtg')).with({scheme: api.OBJECTS_SCHEME}))
            const uri = vscode.Uri.file(path.join(map, 'war3map.wct', 'Map Script.j')).with({scheme: api.PIECE_SCHEME, query: 'header'})
            const piece = await vscode.workspace.openTextDocument(uri)
            const outline = doc => vscode.commands.executeCommand('vscode.executeDocumentSymbolProvider', doc.uri)
            const all = await outline(script)
            check(all?.length > 0, `the script's outline (${all?.length})`)
            const from = Date.now()
            const own = await outline(piece)
            const took = Date.now() - from
            check(!own?.length || own.every(s => s.children), 'a tree of blocks, as a file\'s')
            const folds = await vscode.commands.executeCommand('vscode.executeFoldingRangeProvider', piece.uri)
            check(!own?.length || folds?.length > 0, `its blocks fold (${folds?.length ?? 0})`)
            // Typed in it: names, the block closed, as in a file.
            const editor = await vscode.window.showTextDocument(piece)
            const end = piece.lineCount
            await editor.edit(b => b.insert(new vscode.Position(end, 0), '\nfunction PieceOutlineTest takes nothing returns nothing'))
            const line = piece.lineCount - 1
            const col = piece.lineAt(line).text.length
            editor.selection = new vscode.Selection(line, col, line, col)
            await editor.edit(b => b.insert(new vscode.Position(line, col), '\n'))
            await until(() => /\nendfunction/.test(piece.getText().slice(piece.offsetAt(new vscode.Position(line, 0)))), 'endfunction put under the function')
            check(true, 'a function typed in it closed')
            const names = await vscode.commands.executeCommand('vscode.executeCompletionItemProvider', piece.uri, new vscode.Position(line + 1, 0))
            check(names.items.some(i => (i.label.label ?? i.label) === 'PieceOutlineTest'), `names offered in it (${names.items.length})`)
            check((await until(async () => { const l = await outline(piece); return l?.some(s => s.name === 'PieceOutlineTest') && l }, 'the function in its outline')).every(s => s.children), 'its outline has it')
            check(took < 3000, `the piece's outline in ${took} ms (${own?.length ?? 0} of the script's ${all.length} blocks; ${script.lineCount} lines)`)
        }},
        {name: 'custom-script-gone', run: async () => {
            log('A map\'s custom script deleted from disk, its text and its piece open before: their problems go, the piece isn\'t opened (no file), and the file put back is read again')
            const dir = path.join(root, 'gone')
            fs.rmSync(dir, {recursive: true, force: true})
            fs.mkdirSync(path.join(dir, 'root'), {recursive: true})
            const game = /game=(.*)/.exec(fs.readFileSync(manifest.fsPath, 'utf8'))[1]
            const wct = path.join(dir, 'root', 'war3map.wct')
            const script = vscode.Uri.file(wct).with({scheme: api.OBJECTS_SCHEME})
            const piece = vscode.Uri.file(path.join(wct, 'Map Script.j')).with({scheme: api.PIECE_SCHEME, query: 'header'})
            for (const name of ['war3map.wtg', 'war3map.wct']) fs.writeFileSync(path.join(dir, 'root', name), await vscode.workspace.fs.readFile(vscode.Uri.file(path.join(map, name)).with({scheme: 'wc3map'})))
            fs.writeFileSync(path.join(dir, 'wc3.bni'), `[project]\ngame=${game}\n\n[map]\nroot=root\n`)
            await until(() => api.loadingBadges.ready(), 'the project loaded', 120000)
            const editor = await vscode.window.showTextDocument(await vscode.workspace.openTextDocument(piece), {preview: false})
            // An import of nothing: a problem of the map's script, as the user's.
            await editor.edit(b => b.insert(new vscode.Position(0, 0), '//! import "scripts/init.vj"\n'))
            await editor.document.save()
            const problems = uri => vscode.languages.getDiagnostics(uri).filter(d => /init\.vj/.test(d.message)).length
            await until(() => problems(piece) && problems(script), 'the problem shown in the piece and in the script')
            check(true, 'the import of nothing said, in the piece and in the custom script')
            const bytes = fs.readFileSync(wct)
            const anywhere = () => vscode.languages.getDiagnostics().filter(([u, d]) => u.fsPath.startsWith(wct) && d.length).map(([u]) => u.toString())
            // The sequences run for the file, since `from`.
            const runs = from => api.disk.ran.slice(from).filter(cs => cs.some(c => c.path === wct)).map(cs => cs.filter(c => c.path === wct).map(c => c.kind).join('+')).join(' ')
            check(api.disk.watchers() === 1, `one watcher of the workspace: ${api.disk.watchers()}`)
            await sleep(1000)
            api.disk.ran.length = 0
            fs.rmSync(wct)
            const state = () => JSON.stringify({there: fs.existsSync(wct), left: anywhere(), ran: api.disk.ran, docs: vscode.workspace.textDocuments.filter(d => d.uri.fsPath.startsWith(wct)).map(d => [d.uri.toString().slice(-40), d.isDirty, d.isClosed])})
            await until(() => !anywhere().length, 'the problems gone with the file').catch(e => { throw new Error(`${e.message}: ${state()}`) })
            check(true, 'the file deleted: no problems of it')
            await sleep(3000)
            check(!anywhere().length, `nor later${anywhere().join(' ')}`)
            check(runs(0) === 'deleted', `one sequence for the deletion: ${runs(0)}`)
            await shot('custom-script-gone')
            api.disk.ran.length = 0
            fs.writeFileSync(wct, bytes)
            await until(() => problems(script) || problems(piece), 'the file put back: its problem again')
            check(true, 'the file put back: read again')
            await sleep(1500)
            check(runs(0) === 'created', `one sequence for it: ${runs(0)}`)
            api.disk.ran.length = 0
            // Deleted with no one told (the text kept, no tab): opening looks at the disk.
            await vscode.commands.executeCommand('workbench.action.closeAllEditors')
            fs.rmSync(wct)
            const said = await vscode.workspace.fs.stat(piece).then(() => 'opened', e => e.code)
            check(said === 'FileNotFound', `the piece of no file: ${said}`)
            check(!anywhere().length, 'its problems gone at once')
            await sleep(1500)
            check(runs(0) === 'deleted', `looked at before the watcher's word, told once: ${runs(0)}`)
            // Deleted while the server reads it: its late word changes nothing.
            for (const wait of [0, 50, 100, 200, 400, 800]) {
                fs.writeFileSync(wct, bytes)
                await until(() => vscode.workspace.fs.stat(piece).then(() => true, () => false), 'the piece there again')
                await vscode.window.showTextDocument(await vscode.workspace.openTextDocument(piece), {preview: false})
                await sleep(wait)
                fs.rmSync(wct)
                // From when the extension knows of it: nothing, though the server still reads the rest.
                await until(() => api.disk.gone(wct), 'its deletion told')
                await sleep(500)
                const end = Date.now() + 5000
                while (!anywhere().length && Date.now() < end) await sleep(50)
                check(!anywhere().length, `deleted ${wait} ms after it's opened: no problems ${anywhere().join(' ')}`)
                await vscode.commands.executeCommand('workbench.action.closeAllEditors')
            }
            fs.rmSync(dir, {recursive: true, force: true})
        }},
        {name: 'files-one-way', run: async () => {
            log('Each change on disk is one sequence, and what shows the file follows: a picture, the console, a map opened as a folder')
            const runs = file => api.disk.ran.filter(cs => cs.some(c => c.path === file)).map(cs => cs.filter(c => c.path === file).map(c => c.kind).join('+')).join(' ')
            const fresh = async () => { await sleep(1500); api.disk.ran.length = 0 }
            await until(() => api.loadingBadges.ready(), 'the project loaded', 120000)
            // A picture.
            const tga = path.join(root, 'one.tga')
            const picture = size => Buffer.concat([Buffer.from([0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, size, 0, size, 0, 32, 8]), Buffer.alloc(size * size * 4, 200)])
            fs.writeFileSync(tga, picture(16))
            await fresh()
            const given = vscode.Uri.file(tga)
            await vscode.commands.executeCommand('vscode.openWith', given, 'wc3.image')
            const view = await until(() => api.imageViews.get(given.toString()), 'the picture open')
            const read = view.read ??= []
            await sleep(2000)
            read.length = 0
            fs.writeFileSync(tga, picture(32))
            await until(() => read.length, 'the picture read again')
            await sleep(1500)
            check(read.length === 1 && read[0] === 18 + 32 * 32 * 4, `the picture read again once: ${read}`)
            check(runs(tga) === 'changed', `one sequence: ${runs(tga)}`)
            // The console.
            await vscode.commands.executeCommand('wc3.console.view', manifest)
            const console_ = await until(() => api.consoleViews.get(manifest.fsPath), 'the console')
            await until(() => console_.data, 'the console made', 60000)
            await fresh()
            const asked = []
            console_.ask = async anew => void asked.push(anew ? 'data' : 'code')
            console_.list = async () => void asked.push('list')
            fs.writeFileSync(tga, picture(16))
            await sleep(2000)
            check(asked.join(' ') === 'data', `a picture of the project: the console's data read once: ${asked}`)
            asked.length = 0
            const code = path.join(root, 'one.j')
            fs.writeFileSync(code, '// one\n')
            await sleep(2000)
            check(asked.join(' ') === 'list', `code: its functions looked for once: ${asked}`)
            check(runs(code) === 'created', `one sequence: ${runs(code)}`)
            fs.rmSync(code)
            fs.rmSync(tga)
            // A map as a folder: changed by another program, then by us.
            const [own, other] = ['own.w3x', 'other.w3x'].map(n => path.join(root, n))
            const inOwn = f => vscode.Uri.file(path.join(f, 'one.txt')).with({scheme: 'wc3map'})
            for (const f of [own, other]) fs.copyFileSync(map, f)
            await vscode.workspace.fs.writeFile(inOwn(own), Buffer.from('first'))
            await vscode.workspace.fs.writeFile(inOwn(other), Buffer.from('second'))
            const doc = await vscode.workspace.openTextDocument(inOwn(own))
            await vscode.window.showTextDocument(doc)
            check(doc.getText() === 'first', 'a file in a map open')
            await fresh()
            fs.copyFileSync(other, own)
            await until(() => doc.getText() === 'second', 'the map changed on disk: its text open read again')
            await sleep(1500)
            check(runs(own) === 'changed', `one sequence: ${runs(own)}`)
            await fresh()
            await vscode.workspace.fs.writeFile(inOwn(own), Buffer.from('third'))
            await until(() => doc.getText() === 'third', 'written by us: read again')
            await sleep(1500)
            check(/^\w+$/.test(runs(own)), `one sequence for our write: ${runs(own)}`)
            check(api.disk.watchers() === 1, `still one watcher: ${api.disk.watchers()}`)
            await vscode.commands.executeCommand('workbench.action.closeAllEditors')
            for (const f of [own, other]) fs.rmSync(f)
        }},
        {name: 'lists-and-outside', run: async () => {
            log('The lists of maps and projects follow the disk, each change once; files outside the workspace are followed while shown')
            await until(() => api.loadingBadges.ready(), 'the project loaded', 120000)
            /** A list as its view has it: asked again only when it says it changed. */
            const shown = async (list, of) => {
                const v = {times: 0, names: []}
                const ask = async () => { v.names = (await list.getChildren()).map(of) }
                v.sub = list.onDidChangeTreeData(() => { v.times++; ask() })
                await ask()
                return v
            }
            const maps = await shown(api.mapList, n => n.map)
            const projects = await shown(api.worldEditors.list, n => n.root)
            const follows = async (view, name, there, act, what, times = 1) => {
                await sleep(1500)
                view.times = 0
                act()
                await until(() => view.names.includes(name) === there, what)
                await sleep(1500)
                check(view.names.includes(name) === there && view.times === times, `${what} (asked again ${view.times})`)
            }
            const dir = path.join(root, 'lists')
            const one = path.join(root, 'listed.w3x')
            await follows(maps, one, true, () => fs.copyFileSync(map, one), 'a map copied in: listed')
            const two = path.join(root, 'renamed.w3x')
            await follows(maps, two, true, () => fs.renameSync(one, two), 'renamed: listed by its new name')
            check(!maps.names.includes(one), 'and not by the old')
            await follows(maps, two, false, () => fs.rmSync(two), 'deleted: gone')
            await follows(projects, dir, true, () => { fs.mkdirSync(dir); fs.writeFileSync(path.join(dir, 'wc3.bni'), '[project]\n') }, 'a project made: listed')
            await follows(projects, dir, false, () => fs.rmSync(path.join(dir, 'wc3.bni')), 'its wc3.bni deleted: gone')
            fs.rmSync(dir, {recursive: true})
            // Whole folders, made beside and moved in and out.
            const outside = fs.mkdtempSync(path.join(os.tmpdir(), 'wc3-outside-'))
            const made = path.join(outside, 'lists')
            fs.mkdirSync(made)
            fs.writeFileSync(path.join(made, 'wc3.bni'), '[project]\n')
            fs.copyFileSync(map, path.join(made, 'in.w3x'))
            await follows(projects, dir, true, () => fs.renameSync(made, dir), 'a folder moved in: its project listed')
            check(maps.names.includes(path.join(dir, 'in.w3x')), 'and its map')
            await follows(maps, path.join(dir, 'in.w3x'), false, () => fs.renameSync(dir, made), 'the folder moved out: its map gone')
            check(!projects.names.includes(dir), 'and its project')
            maps.sub.dispose()
            projects.sub.dispose()

            // Outside the workspace.
            const runs = file => api.disk.ran.filter(cs => cs.some(c => c.path === file)).map(cs => cs.filter(c => c.path === file).map(c => c.kind).join('+')).join(' ')
            const quiet = async () => { await sleep(1500); api.disk.ran.length = 0 }
            const closed = async () => {
                await vscode.commands.executeCommand('workbench.action.closeAllEditors')
                await until(() => api.disk.watchers() === 1, 'closed: not watched any more', 240000)
                check(true, 'closed: its folder not watched')
            }
            check(api.disk.watchers() === 1, `nothing outside shown: one watcher (${api.disk.watchers()})`)
            const tga = path.join(outside, 'one.tga')
            const picture = size => Buffer.concat([Buffer.from([0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, size, 0, size, 0, 32, 8]), Buffer.alloc(size * size * 4, 200)])
            fs.writeFileSync(tga, picture(16))
            const uri = vscode.Uri.file(tga)
            await vscode.commands.executeCommand('vscode.openWith', uri, 'wc3.image')
            const view = await until(() => api.imageViews.get(uri.toString()), 'the picture open')
            const read = view.read ??= []
            await quiet()
            check(api.disk.watchers() === 2, `a picture outside shown: its folder watched (${api.disk.watchers()})`)
            read.length = 0
            fs.writeFileSync(tga, picture(32))
            await until(() => read.length, 'the picture outside read again')
            await sleep(1500)
            check(read.length === 1 && runs(tga) === 'changed', `read again once: ${read}, ${runs(tga)}`)
            await closed()
            // A binary file as text.
            const strings = path.join(outside, 'war3map.wct')
            const wct = async () => vscode.workspace.fs.readFile(vscode.Uri.file(path.join(map, 'war3map.wct')).with({scheme: 'wc3map'}))
            fs.writeFileSync(strings, await wct())
            const text = vscode.Uri.file(strings).with({scheme: api.OBJECTS_SCHEME})
            const doc = await vscode.workspace.openTextDocument(text)
            await vscode.window.showTextDocument(doc, {preview: false})
            // Another text of it, as another program would write it.
            const before = doc.getText()
            const edit = new vscode.WorkspaceEdit()
            const header = doc.getText().split(/\r?\n/).findIndex(l => /TESH/.test(l))
            edit.insert(text, new vscode.Position(header, 0), '// another\n')
            const first = fs.readFileSync(strings)
            await vscode.workspace.applyEdit(edit)
            await doc.save()
            const second = fs.readFileSync(strings)
            check(!first.equals(second) && doc.getText() !== before, 'a custom script outside: edited and saved')
            await quiet()
            fs.writeFileSync(strings, first)
            await until(() => doc.getText() === before, 'written by another program: read again')
            await sleep(1500)
            check(runs(strings) === 'changed', `one sequence: ${runs(strings)}`)
            await quiet()
            fs.rmSync(strings)
            await until(() => runs(strings), 'its deletion told')
            await sleep(1500)
            check(runs(strings) === 'deleted', `deleted, one sequence: ${runs(strings)}`)
            check(!vscode.languages.getDiagnostics(text).length, 'no problems of it')
            await quiet()
            fs.writeFileSync(strings, second)
            await until(() => doc.getText() !== before, 'put back with another text: read again')
            await sleep(1500)
            check(runs(strings) === 'created', `one sequence: ${runs(strings)}`)
            await closed()
            // A map.
            const own = path.join(outside, 'own.w3x')
            const other = path.join(root, 'other.w3x')
            const inMap = f => vscode.Uri.file(path.join(f, 'one.txt')).with({scheme: 'wc3map'})
            for (const [f, t] of [[own, 'first'], [other, 'second']]) {
                fs.copyFileSync(map, f)
                await vscode.workspace.fs.writeFile(inMap(f), Buffer.from(t))
            }
            const inside = await vscode.workspace.openTextDocument(inMap(own))
            await vscode.window.showTextDocument(inside, {preview: false})
            await quiet()
            fs.copyFileSync(other, own)
            await until(() => inside.getText() === 'second', 'a map outside changed: its text read again')
            await sleep(1500)
            check(runs(own) === 'changed', `one sequence: ${runs(own)}`)
            await closed()
            fs.rmSync(other)
            fs.rmSync(outside, {recursive: true, force: true})
        }},
        {name: 'model-by-data-name', run: async () => {
            log('A model field\'s eye on a name the map\'s data gives (Diablo III beta\'s war3mapImported\\tile_carpet[tile].mdl, the map has its .MDX): the model opened as the game finds it')
            await vscode.commands.executeCommand('wc3.storage.openFile', {root, name: 'war3mapImported\\tile_carpet[tile].mdl'})
            const doc = await until(() => vscode.workspace.textDocuments.find(d => /tile_carpet\[tile\]\.mdl$/i.test(d.uri.path)), 'the model opened')
            check(/^\s*(\/\/.*\n\s*)*Version\s*\{/.test(doc.getText()), `its text, MDL (${doc.getText().length} characters)`)
            await sleep(2000)
            await shot('model-by-data-name')
            await vscode.commands.executeCommand('workbench.action.closeAllEditors')
        }},
        {name: 'thing-popup', editor: true, run: async () => {
            log('A thing double-clicked: a window where it stands, its type in the object editor; a wall laid down as a floor by its type\'s maxRoll (Diablo III beta\'s D01M, maxRoll=-180.64: 3π/2 radians)')
            const page = m => we.panel.webview.postMessage(m)
            page({type: 'tool', tool: 'select'})
            page({type: 'look', world: true, x: 4420.86, y: -9621.25, z: 249.6, distance: 9, vertical: -1.5, horizontal: 0})
            await sleep(1500)
            await shot('floor-wall')
            we.thingPopup = undefined
            page({type: 'dblclick', x: 0, y: 0})
            const popup = await until(() => we.thingPopup?.open && we.thingPopup.object && we.thingPopup, 'the window shows the thing under the mouse')
            const id = popup.object
            check(popup.fields.x !== undefined && popup.fields.facing !== undefined, `where it stands (x ${popup.fields.x}, y ${popup.fields.y}, facing ${popup.fields.facing})`)
            check(!popup.disabled, `${popup.title}: ${popup.object}`)
            await shot('thing-popup')
            page({type: 'thingPopupObject'})
            await until(() => we.objectShown?.open && we.objectShown.id === id, `the object editor shows ${id}`)
            check(true, `the object editor: ${id} picked (list ${we.objectShown.kind})`)
            check(!we.thingPopup.open, 'the window closed')
            await shot('object-editor')
        }},
        {name: 'camera-keys', editor: true, run: async () => {
            log('The camera by the keys: Page Up and Page Down, the arrows, Home; the camera never under the ground (the developer\'s, the game\'s, one a thing was looked at with)')
            const page = m => we.panel.webview.postMessage(m)
            const key = async (k, ms) => {
                we.cameraAt = undefined
                page({type: 'key', key: k, ms})
                return await until(() => we.cameraAt, `${k} held`)
            }
            page({type: 'look', x: 60, y: 60, distance: 20, vertical: -0.6, horizontal: 0})
            const first = await key('F13', 100)
            await shot('camera')
            const up = await key('PageUp', 700)
            check(up.position[2] > first.position[2] + 1, `Page Up raises it (${first.position[2].toFixed(2)} to ${up.position[2].toFixed(2)})`)
            await shot('camera-up')
            const there = await key('ArrowUp', 400)
            check(there.position[1] > up.position[1] + 0.5 && there.position[2] > first.position[2] + 1, 'the arrow moves it, as high as it was')
            for (const [name, how] of [['the developer\'s', {}], ['the game\'s', {gameCamera: true}], ['one looked at', null]]) {
                await key('Home', 1)
                if (how) page({type: 'show', show: {gameCamera: false, ...how}})
                page({type: 'look', x: 60, y: 60, distance: 20, vertical: -0.6, horizontal: 0, ...(how ? {} : {z: 3})})
                const down = await key('PageDown', 2500)
                check(down.over > 0.4 && down.over < 1, `${name}: Page Down stops over the ground (${down.over.toFixed(2)})`)
            }
            await shot('camera-down')
            page({type: 'show', show: {gameCamera: false}})
            await key('Home', 1)
        }},
        {name: 'gestures', editor: true, run: async () => {
            log('The trackpad and the wheel: a pinch zooms the way of the fingers, two fingers move (Alt: turn), the wheel zooms')
            const page = m => we.panel.webview.postMessage(m)
            const wheel = async (...events) => {
                await sleep(500)
                we.cameraAt = undefined
                page({type: 'wheel', events})
                return await until(() => we.cameraAt, 'the camera after')
            }
            const notch = process.platform === 'darwin' ? 12 : 120
            page({type: 'look', x: 30, y: 30, distance: 20, vertical: -0.9, horizontal: 0})
            const first = await wheel()
            let was = first
            let at = await wheel({deltaY: -10, wheelDeltaY: 120, ctrlKey: true}, {deltaY: -10, wheelDeltaY: 120, ctrlKey: true})
            check(Math.abs(at.distance / was.distance - Math.exp(-0.2)) < 1e-6, `fingers apart: nearer, as far as they went (${was.distance.toFixed(2)} to ${at.distance.toFixed(2)})`)
            was = at
            at = await wheel({deltaY: 10, wheelDeltaY: -120, ctrlKey: true}, {deltaY: 10, wheelDeltaY: -120, ctrlKey: true})
            check(Math.abs(at.distance - first.distance) < 1e-6 && at.position[0] === was.position[0], 'fingers together: back where it was')
            was = at
            // (The second is as a notch is: the same gesture still.)
            at = await wheel({deltaX: 7, deltaY: 0, wheelDeltaX: -21}, {deltaX: 40, deltaY: 0, wheelDeltaX: -120})
            check(at.position[0] > was.position[0] && Math.abs(at.position[1] - was.position[1]) < 1e-6 && at.distance === was.distance, 'two fingers to the left: what is on the right comes, the distance kept')
            was = at
            at = await wheel({deltaY: 7, wheelDeltaY: -21}, {deltaY: 40, wheelDeltaY: -120})
            check(at.position[1] < was.position[1] && at.distance === was.distance, 'two fingers up: what is below comes')
            was = at
            at = await wheel({deltaX: 7, deltaY: 5, wheelDeltaX: -21, wheelDeltaY: -15, altKey: true})
            check(at.horizontal !== was.horizontal && at.vertical !== was.vertical && at.position[0] === was.position[0], 'with Alt they turn it')
            was = at
            at = await wheel({deltaY: -notch / 3, wheelDeltaY: notch})
            check(at.distance < was.distance && at.position[0] === was.position[0], 'the wheel up: nearer, nothing moved')
            await shot('gestures')
        }},
        {name: 'convert', run: async () => {
            log('Convert Images: a BLP no bigger than what it is for, every mip in it')
            const from = path.join(root, 'big.tga')
            const head = Buffer.alloc(18)
            head[2] = 2
            head.writeUInt16LE(1024, 12)
            head.writeUInt16LE(512, 14)
            head[16] = 32
            head[17] = 8
            fs.writeFileSync(from, Buffer.concat([head, Buffer.alloc(1024 * 512 * 4, 200)]))
            for (const [side, width, height] of [[64, 64, 32], [512, 512, 256], [0, 1024, 512]]) {
                const done = await vscode.commands.executeCommand('wc3.image.convert', vscode.Uri.file(from), undefined, {to: 'blp', quality: 85, side, existing: 'overwrite'})
                check(done?.converted?.length === 1, `for ${side}: converted`)
                const b = fs.readFileSync(path.join(root, 'big.blp'))
                const levels = Array.from({length: 16}, (_, i) => b.readUInt32LE(92 + i * 4)).filter(Boolean).length
                check(b.readUInt32LE(12) === width && b.readUInt32LE(16) === height && levels === Math.log2(width) + 1, `${b.readUInt32LE(12)}x${b.readUInt32LE(16)}, ${levels} mips, ${b.length} bytes`)
            }
        }},
        {name: 'gestures-model', run: async () => {
            log('The trackpad over a model: two fingers turn it, a pinch brings it nearer (the pictures)')
            await vscode.commands.executeCommand('wc3.storage.openFile', {root, name: 'Units\\Human\\Footman\\Footman.mdx'})
            const doc = await until(() => vscode.workspace.textDocuments.find(d => /footman\.mdx$/i.test(d.uri.path)), 'the model opened')
            const uri = doc.uri.toString()
            await sleep(3000)
            await shot('model')
            for (const [name, wheel] of [['model-turned', [{deltaX: 70, deltaY: 7, wheelDeltaX: -210, wheelDeltaY: -21}]], ['model-nearer', Array(4).fill({deltaY: -10, ctrlKey: true})]]) {
                check(await vscode.commands.executeCommand('wc3.model.test', {uri, wheel}), `${name}: sent`)
                await shot(name)
            }
            await vscode.commands.executeCommand('workbench.action.closeAllEditors')
        }},
        {name: 'pathing-show', editor: true, run: async () => {
            log('The pathing brush seen (a flat map): its panel, the shapes, Replace, Add, Remove, its cells under the mouse')
            await until(() => we.overlays?.pathing > 0, 'the pathing read', 30000)
            const page = m => we.panel.webview.postMessage(m)
            const [x, y] = [we.map.width / 2, we.map.height / 2]
            page({type: 'look', x: x - 0.5, y, distance: 11, vertical: -1.5, horizontal: 0})
            page({type: 'show', show: {pathing: true, minimap: false, shadows: false}})
            const lay = async (brush, cells) => {
                const was = we.overlays
                page({type: 'brush', brush, cells})
                await until(() => we.overlays !== was, `${brush.tool} laid`)
            }
            // Each shape, of one flag each.
            const at = [x - 4, x, x + 4]
            for (const [k, [shape, flags]] of [['circle', 2], ['square', 4], ['diamond', 8]].entries()) await lay({tool: 'pathingReplace', pathingSize: 11, flags, shape}, [[at[k] + 0.125, y + 0.125]])
            page({type: 'tools'})
            await shot('shapes')
            // Squares of no walking and no building: in each a smaller one replaced, added, removed.
            for (const a of at) await lay({tool: 'pathingReplace', pathingSize: 11, flags: 10, shape: 'square'}, [[a + 0.125, y + 0.125]])
            await lay({tool: 'pathingReplace', pathingSize: 5, flags: 4, shape: 'square'}, [[at[0] + 0.125, y + 0.125]])
            await lay({tool: 'pathingOn', pathingSize: 5, flags: 4, shape: 'square'}, [[at[1] + 0.125, y + 0.125]])
            await lay({tool: 'pathingOff', pathingSize: 5, flags: 2, shape: 'square'}, [[at[2] + 0.125, y + 0.125]])
            await shot('operations')
            await lay({tool: 'pathingReplace', pathingSize: 9, flags: 2, shape: 'diamond'}, [[at[0] + 0.125, y - 8]])
            page({type: 'hover', x: 0, y: -0.75})
            await shot('under-the-mouse')
        }},
        {name: 'pathing-brush', editor: true, run: async () => {
            log('The pathing brush (as HiveWE\'s Pathing Palette): Replace, Add and Remove on the quarter-tile grid, Circle / Square / Diamond, 0x80 kept in step on dry land (1.26a), Export and Import as a PNG picture, Undo and Save')
            await until(() => we.overlays?.pathing > 0, 'the pathing read', 30000)
            const page = m => we.panel.webview.postMessage(m)
            const cellInfo = async (x, y) => {
                we.pathingCell = undefined
                page({type: 'pathingCell', x, y})
                return await until(() => we.pathingCell, `pathingCell (${x}, ${y})`)
            }
            const info0 = await cellInfo(0, 0)
            const [tx, ty] = [Math.floor(info0.width / 2), Math.floor(info0.height / 2)]
            const cellAt = async (x, y) => (await cellInfo(x, y)).flags
            const mid = await cellAt(tx, ty)
            const cx = (tx + 0.25) / 4, cy = (ty + 0.25) / 4

            // Size 1 pathing cell, Replace with No flying (4) alone: only (tx, ty) changes, walk/build cleared.
            const v0 = we.overlays
            page({type: 'brush', brush: {tool: 'pathingReplace', pathingSize: 1, flags: 4, shape: 'circle'}, cells: [[cx, cy]]})
            await until(() => we.overlays !== v0 && we.state?.dirty, '1x1 Replace painted')
            const afterReplace = await cellAt(tx, ty)
            check((afterReplace & 14) === 4 && (afterReplace & 0x80) === 0, `1x1 Replace set no-fly alone and cleared 0x80 (${afterReplace})`)

            // Add No walking (2): on dry land (0x40), 0x80 is set with it; on water, not.
            const v1 = we.overlays
            page({type: 'brush', brush: {tool: 'pathingOn', pathingSize: 1, flags: 2, shape: 'circle'}, cells: [[cx, cy]]})
            await until(() => we.overlays !== v1, '1x1 Add painted')
            const afterAdd = await cellAt(tx, ty)
            check((afterAdd & 14) === 6 && (((afterAdd & 0x40) !== 0) === ((afterAdd & 0x80) !== 0)), `Add kept no-fly, added no-walk, synced 0x80 (${afterAdd})`)

            // Remove No walking (2) with a Diamond of size 3: (tx, ty) loses no-walk and 0x80, keeps no-fly.
            const v2 = we.overlays
            page({type: 'brush', brush: {tool: 'pathingOff', pathingSize: 3, flags: 2, shape: 'diamond'}, cells: [[cx, cy]]})
            await until(() => we.overlays !== v2, '3x3 Diamond Remove painted')
            const afterRemove = await cellAt(tx, ty)
            check((afterRemove & 14) === 4 && (afterRemove & 0x80) === 0, `Remove cleared no-walk and 0x80 (${afterRemove})`)

            // Export as PNG and Import back, then Undo all four edits.
            const png = path.join(out, 'pathing_map.png')
            we.state = undefined
            page({type: 'pathingFile', action: 'export', path: png})
            await until(() => we.state?.message?.includes('Exported'), 'PNG exported')
            check(fs.existsSync(png) && fs.statSync(png).size > 32, 'pathing_map.png written')
            const v3 = we.overlays
            page({type: 'pathingFile', action: 'import', path: png})
            await until(() => we.overlays !== v3, 'PNG imported back')
            check((await cellAt(tx, ty)) === afterRemove, 'imported PNG matches exported pathing')

            for (let i = 0; i < 4; i++) {
                const prev = we.overlays
                page({type: 'undo'})
                await until(() => we.overlays !== prev, `undo ${i + 1}`)
            }
            check((await cellAt(tx, ty)) === mid, `undone back to original (${mid})`)
        }},
        {name: 'preview-glow', run: async () => {
            log('A preview with a transparent background (as made for the site): additive light (a glow, particles\' quads) its brightness of opacity, no black boxes. Power Generator (CrystalShield): drawn over black and over white, its still written')
            const host = await vscode.commands.executeCommand('wc3.model.previewHost', 'WC3: Model previews')
            const view = await host.open(root, 'Doodads\\Cityscape\\Props\\CrystalShield\\CrystalShield.mdx')
            const dir = path.join(out, 'preview')
            fs.mkdirSync(dir, {recursive: true})
            let r
            try {
                for (let i = 0; i < 40; i++) {
                    await sleep(i ? 500 : 800)
                    r = await vscode.commands.executeCommand('wc3.model.frames', {
                        uri: view.document.uri.toString(), square: 256, still: true, to: dir, name: 'crystal',
                        camera: {zoom: 0.8},
                        show: {grid: false, bones: false, attachments: false, collisions: false, events: false, sounds: false},
                        frames: {format: 'webp', fps: 15, max: 15, quality: 0.9, angles: 1, transparent: true},
                    })
                    if (r?.ok || (r && r.error !== 'nothing drawn')) break
                }
            } finally {
                host.close(view)
            }
            log(`  ${JSON.stringify(r)}`)
            check(!!r?.ok && r.files.some(f => f.endsWith('_still.webp')), 'the still written')
        }},
        {name: 'code-panel', run: async () => {
            log('Console: units as the code changes them (wc3-run\'s code-panel), dialogs\' windows (code-dialog)')
            const open = async (name, start) => {
                const dir = path.join(__dirname, '../../../wc3-run/tests/maps', name)
                const own = vscode.Uri.file(path.join(dir, 'wc3.bni'))
                await vscode.commands.executeCommand('wc3.console.view', own)
                const view = api.consoleViews.get(own.fsPath)
                await until(() => view.data && view.movers.length, 'the console made, its functions listed', 60000)
                await view.said({type: 'mover', file: path.join(dir, 'src/tests.j'), name: start})
                await until(() => view.data.moves, 'the function run')
                await vscode.commands.executeCommand('workbench.action.closeSidebar')
                view.panel.reveal()
                await sleep(1000)
                return view
            }
            const node = (view, name) => view.data.nodes.find(n => n.name === name && n.shown && !n.gone)
            let view = await open('code-panel', 'CodePanel.Start')
            const next = async () => {
                const was = view.data.moves.time
                await view.post({type: 'test', name: '', press: 'next'})
                await until(() => view.data.moves.time > was, 'gone on to the next')
            }
            check(node(view, 'InfoPanelIconHeroStrengthValue').draw.text === '47 |CFF00FF00+6|R', 'the hero\'s strength as the code and its items make it')
            await next()
            await next()
            await sleep(500)
            await shot('code-panel-hero')
            for (let i = 0; i < 12 && node(view, 'CodeStep')?.draw.text !== 'dead'; i++) await next()
            check(view.data.picked === null && !view.data.units.some(u => u.id === 'hpea'), 'the dead let go, the list without them')
            await sleep(500)
            await shot('code-panel-none')
            await vscode.commands.executeCommand('workbench.action.closeAllEditors')

            view = await open('code-dialog', 'CodeDialog.Start')
            const button = k => view.data.nodes.filter(n => n.button !== undefined && !n.gone)[k]
            check(button(1)?.code === 'BlzGetFrameByName("ScriptDialogButton", 2)', 'the dialog\'s window made, its buttons')
            await shot('code-dialog')
            for (const step of ['dialog-2', 'dialog-3']) {
                await view.post({type: 'test', name: '', code: button(0).code, play: true})
                await until(() => !view.data.moves.dialogs.length, 'clicked: it\'s gone')
                check(!node(view, 'ScriptDialog'), 'its window too')
                await view.post({type: 'test', name: '', press: 'next'})
                await until(() => node(view, 'CodeStep')?.draw.text === step, 'the next one shown')
            }
            await sleep(500)
            await shot('code-dialog-long')
            await vscode.commands.executeCommand('workbench.action.closeAllEditors')
        }},
        {name: 'code-healing', run: async () => {
            log('Console: life and mana coming back, the time of the day (wc3-run\'s code-healing)')
            const dir = path.join(__dirname, '../../../wc3-run/tests/maps/code-healing')
            const own = vscode.Uri.file(path.join(dir, 'wc3.bni'))
            await vscode.commands.executeCommand('wc3.console.view', own)
            const view = api.consoleViews.get(own.fsPath)
            await until(() => view.data && view.movers.length, 'the console made, its functions listed', 60000)
            await view.said({type: 'mover', file: path.join(dir, 'src/tests.j'), name: 'CodeHealing.Start'})
            await until(() => view.data.moves, 'the function run')
            await vscode.commands.executeCommand('workbench.action.closeSidebar')
            view.panel.reveal()
            await sleep(1000)
            const line = start => view.data.nodes.filter(f => f.name?.startsWith('CodeTold')).map(f => f.draw?.text ?? '').find(t => t.startsWith(start)) ?? ''
            for (let i = 0; i < 300 && !line('comes to').includes('(0 e59'); i++) {
                const was = view.data.moves.time
                await view.post({type: 'test', name: '', press: 'next'})
                await until(() => view.data.moves.time > was, 'gone on to the next')
            }
            check(line('paladin:').includes('101.350,10.850'), 'a hero\'s life and mana after a second')
            check(line('comes to').includes('(1 e59 s0 102.000,11.259'), 'its limit come to: told')
            check(view.data.moves.mends && view.data.moves.hour === 12, 'more to come back; the hour the code set')
            await sleep(500)
            await shot('code-healing')
            await vscode.commands.executeCommand('workbench.action.closeAllEditors')
        }},
        {name: 'code-items', run: async () => {
            log('Console: items taken, dropped and used, by the code and by the player (wc3-run\'s code-items)')
            const dir = path.join(__dirname, '../../../wc3-run/tests/maps/code-items')
            const own = vscode.Uri.file(path.join(dir, 'wc3.bni'))
            await vscode.commands.executeCommand('wc3.console.view', own)
            const view = api.consoleViews.get(own.fsPath)
            await until(() => view.data && view.movers.length, 'the console made, its functions listed', 60000)
            await view.said({type: 'mover', file: path.join(dir, 'src/tests.j'), name: 'CodeItems.Start'})
            await until(() => view.data.moves, 'the function run')
            await vscode.commands.executeCommand('workbench.action.closeSidebar')
            view.panel.reveal()
            await sleep(1000)
            const line = start => view.data.nodes.filter(f => f.name?.startsWith('CodeTold')).map(f => f.draw?.text ?? '').find(t => t.startsWith(start)) ?? ''
            for (let i = 0; i < 300 && !line('the player'); i++) {
                const was = view.data.moves.time
                await view.post({type: 'test', name: '', press: 'next'})
                await until(() => view.data.moves.time > was, 'gone on to the next')
            }
            check(line('a potion').includes('(50 hh pheac0own1h0m- o852008') && line('a potion').includes('[l350/650'), 'a potion used: told, its life given')
            check(line('tomes').includes('x300'), 'tomes: what they do')
            const mine = () => line('the player')
            const act = async (m, what, is) => {
                await view.post({type: 'test', name: '', ...m})
                await until(is, what)
            }
            const slots = () => view.data.nodes.filter(n => n.about?.kind === 'item').map(n => `${n.about.slot}${n.about.id}`).join()
            await act({command: 'phea', play: true}, 'a potion clicked: used, gone', () => mine().includes('(48 hh pheac0own1h0m- o852008') && !slots().includes('phea'))
            await act({command: 'whwd', play: true}, 'wards clicked: where to is asked', () => true)
            await sleep(400)
            await shot('code-items-aim')
            await act({place: '900, 1300'}, 'their place given: used, a charge less', () => mine().includes('whwdc2own1h1m- o852009'))
            await act({command: 'ratf', play: true, right: true}, 'a right click: taken up', () => true)
            await sleep(300)
            await act({command: 'whwd', play: true}, 'put in the other\'s slot', () => slots().includes('1ratf') && slots().includes('3whwd') && mine().includes('o852003'))
            await sleep(500)
            await shot('code-items')
            await vscode.commands.executeCommand('workbench.action.closeAllEditors')
        }},
        {name: 'code-regions', run: async () => {
            log('Console: units entering and leaving regions, coming in range (wc3-run\'s code-regions)')
            const dir = path.join(__dirname, '../../../wc3-run/tests/maps/code-regions')
            const own = vscode.Uri.file(path.join(dir, 'wc3.bni'))
            await vscode.commands.executeCommand('wc3.console.view', own)
            const view = api.consoleViews.get(own.fsPath)
            await until(() => view.data && view.movers.length, 'the console made, its functions listed', 60000)
            await view.said({type: 'mover', file: path.join(dir, 'src/tests.j'), name: 'CodeRegions.Start'})
            await until(() => view.data.moves, 'the function run')
            await vscode.commands.executeCommand('workbench.action.closeSidebar')
            view.panel.reveal()
            await sleep(1000)
            const line = start => view.data.nodes.filter(f => f.name?.startsWith('CodeTold')).map(f => f.draw?.text ?? '').find(t => t.startsWith(start)) ?? ''
            for (let i = 0; i < 80 && !line('range, two').includes('e61'); i++) {
                const was = view.data.moves.time
                await view.post({type: 'test', name: '', press: 'next'})
                await until(() => view.data.moves.time > was, 'gone on to the next')
            }
            check(line('setx').includes('(0 e5 foot infoot out- A'), 'put in a region: told')
            check(line('walks').includes('B p- 0111 1410.'), 'walked in another: told where it did')
            check(line('range, two').includes('(7 e61 foot'), 'in a unit\'s range: told')
            const enters = view.data.moves.events.find(e => e.name === 'EnterRegion' && e.act)
            check(enters, 'one that can be made to come')
            await shot('code-regions')
            await vscode.commands.executeCommand('workbench.action.closeAllEditors')
        }},
        {name: 'code-places', run: async () => {
            log('Console: locations, rects and regions (wc3-run\'s code-places)')
            const dir = path.join(__dirname, '../../../wc3-run/tests/maps/code-places')
            const own = vscode.Uri.file(path.join(dir, 'wc3.bni'))
            await vscode.commands.executeCommand('wc3.console.view', own)
            const view = api.consoleViews.get(own.fsPath)
            await until(() => view.data && view.movers.length, 'the console made, its functions listed', 60000)
            await view.said({type: 'mover', file: path.join(dir, 'src/tests.j'), name: 'CodePlaces.Start'})
            await until(() => view.data.moves, 'the function run')
            await vscode.commands.executeCommand('workbench.action.closeSidebar')
            view.panel.reveal()
            await sleep(1000)
            const all = () => view.data.nodes.filter(f => f.name?.startsWith('CodeTold')).map(f => f.draw?.text ?? '')
            const has = text => all().some(t => t.includes(text))
            for (let i = 0; i < 80 && !has('divineshield'); i++) {
                const was = view.data.moves.time
                await view.post({type: 'test', name: '', press: 'next'})
                await until(() => view.data.moves.time > was, 'gone on to the next')
            }
            check(has('points 100.250,-50.500 0101'), 'a location made and asked')
            check(has('heights 84.375 62.578'), 'the terrain\'s height')
            check(has('regions -512.000,-256.000,-128.000,320.000'), 'the map\'s own region')
            check(has('{39 600.000,900.000 600.000} 1 null 0 gone 0'), 'ordered to a location; to none not')
            check(has('(275 0.000,0.000 0)'), 'a spell\'s target told, then let go')
            await shot('code-places')
            await vscode.commands.executeCommand('workbench.action.closeAllEditors')
        }},
        {name: 'code-spells', run: async () => {
            log('Console: what is told of spells, by the code and by the player (wc3-run\'s code-spells)')
            const dir = path.join(__dirname, '../../../wc3-run/tests/maps/code-spells')
            const own = vscode.Uri.file(path.join(dir, 'wc3.bni'))
            await vscode.commands.executeCommand('wc3.console.view', own)
            const view = api.consoleViews.get(own.fsPath)
            await until(() => view.data && view.movers.length, 'the console made, its functions listed', 60000)
            await view.said({type: 'mover', file: path.join(dir, 'src/tests.j'), name: 'CodeSpells.Start'})
            await until(() => view.data.moves, 'the function run')
            await vscode.commands.executeCommand('workbench.action.closeSidebar')
            view.panel.reveal()
            await sleep(1000)
            const told = n => view.data.nodes.find(f => f.name === `CodeTold${n}`)?.draw.text ?? ''
            const on = async (what, is) => {
                for (let i = 0; i < 80 && !is(); i++) {
                    const was = view.data.moves.time
                    await view.post({type: 'test', name: '', press: 'next'})
                    await until(() => view.data.moves.time > was, 'gone on to the next')
                }
                check(is(), what)
            }
            await on('Holy Light by the code: all five told', () => told(2).includes('(276 ') && told(2).includes('(274 t0.50'))
            await on('the third step\'s done', () => told(4).includes('(276 '))
            // The player's, as the hero's free.
            await on('the hero free', () => told(4).includes('end'))
            await view.post({type: 'test', name: '', command: 'AHre', play: true})
            await until(() => told(4).includes('(273 t') && told(4).includes('a1095266917'), 'Resurrection clicked: its events told')
            await sleep(500)
            await shot('code-spells')
            await vscode.commands.executeCommand('workbench.action.closeAllEditors')
        }},
        {name: 'code-orders', run: async () => {
            log('Console: orders, by the code and by the player (wc3-run\'s code-orders)')
            const dir = path.join(__dirname, '../../../wc3-run/tests/maps/code-orders')
            const own = vscode.Uri.file(path.join(dir, 'wc3.bni'))
            await vscode.commands.executeCommand('wc3.console.view', own)
            const view = api.consoleViews.get(own.fsPath)
            await until(() => view.data && view.movers.length, 'the console made, its functions listed', 60000)
            await view.said({type: 'mover', file: path.join(dir, 'src/tests.j'), name: 'CodeOrders.Start'})
            await until(() => view.data.moves, 'the function run')
            await vscode.commands.executeCommand('workbench.action.closeSidebar')
            view.panel.reveal()
            await sleep(1000)
            const told = n => view.data.nodes.find(f => f.name === `CodeTold${n}`)?.draw.text ?? ''
            const lit = () => view.data.nodes.filter(n => n.draw?.blend === 'ADD' && n.level !== 5).map(n => view.data.nodes[n.parent]?.about?.id).filter(Boolean).join()
            await view.post({type: 'test', name: '', press: 'next'})
            await until(() => told(2).includes('851972'), 'the first order told')
            const act = async (m, what, is) => {
                await view.post({type: 'test', name: '', ...m})
                await until(is, what)
            }
            await act({command: 'CmdHoldPos', play: true}, 'Hold clicked: told, lit', () => told(2).includes('851993holdposition now 851993') && lit() === 'CmdHoldPos')
            await act({command: 'CmdMove', play: true}, 'Move clicked', () => true)
            await sleep(400)
            await shot('code-orders-aim')
            await act({place: '300, -400'}, 'its place given: told', () => told(2).includes('851986move 300,-400') && lit() === 'CmdMove')
            await act({link: 'right click…'}, 'a right click', () => true)
            await sleep(300)
            await act({place: '-200 -300'}, 'at a place', () => told(2).includes('851971smart -200,-300'))
            for (let i = 0; i < 80 && !told(30); i++) {
                const was = view.data.moves.time
                await view.post({type: 'test', name: '', press: 'next'})
                await until(() => view.data.moves.time > was, 'gone on to the next')
            }
            check(told(5).includes('851986move -200,-500'), 'the code\'s orders')
            await act({command: 'Aslo', play: true, right: true}, 'Slow cast by itself: a right click on its button', () => told(30).includes('852076slowon now 0'))
            await sleep(500)
            await shot('code-orders')
            await vscode.commands.executeCommand('workbench.action.closeAllEditors')
        }},
        {name: 'code-group', run: async () => {
            log('Console: several units selected, by the code and by the player (wc3-run\'s code-group); gold, lumber, food (code-resources)')
            const open = async (name, start) => {
                const dir = path.join(__dirname, '../../../wc3-run/tests/maps', name)
                const own = vscode.Uri.file(path.join(dir, 'wc3.bni'))
                await vscode.commands.executeCommand('wc3.console.view', own)
                const view = api.consoleViews.get(own.fsPath)
                await until(() => view.data && view.movers.length, 'the console made, its functions listed', 60000)
                await view.said({type: 'mover', file: path.join(dir, 'src/tests.j'), name: start})
                await until(() => view.data.moves, 'the function run')
                await vscode.commands.executeCommand('workbench.action.closeSidebar')
                view.panel.reveal()
                await sleep(1000)
                return view
            }
            const said = (view, name) => view.data.nodes.find(n => n.name === name && n.shown && !n.gone)?.draw.text
            const go = async (view, step) => {
                for (let i = 0; i < 40 && said(view, 'CodeStep') !== step; i++) {
                    const was = view.data.moves.time
                    await view.post({type: 'test', name: '', press: 'next'})
                    await until(() => view.data.moves.time > was, 'gone on to the next')
                }
                check(said(view, 'CodeStep') === step, `at ${step}`)
                await sleep(700)
            }
            let view = await open('code-group', 'CodeGroup.Start')
            const named = () => view.data.group.map(i => view.data.units.find(u => u.index === i).id).join()
            await go(view, 'group-3')
            await shot('code-group-3')
            await go(view, 'group-5')
            check(view.data.group.length === 12, 'twelve at most')
            await shot('code-group-5')
            await go(view, 'group-21')
            check(named() === 'Hpal,hsor,hfoo,hfoo' && view.data.picked === view.data.group[2], `the footmen's turn: ${named()}`)
            const face = async k => {
                const n = view.data.moves.played.length
                await view.post({type: 'test', face: view.data.group[k], play: true})
                await until(() => view.data.moves.played.length > n, 'done')
            }
            await face(1)
            check(view.data.picked === view.data.group[1] && view.data.group.length === 4, 'its button clicked: the sorceress\'s turn')
            await view.post({type: 'test', name: '', key: 'Tab'})
            await until(() => view.data.picked === view.data.group[2], 'Tab: the footmen\'s')
            await face(1)
            await face(1)
            check(named() === 'hsor', 'clicked again: it alone')
            await view.said({type: 'play', act: {frame: '', act: 'add', value: view.data.units.find(u => u.id === 'Hpal').index}})
            check(named() === 'Hpal,hsor', 'one more with it')
            await view.post({type: 'test', name: 'none'})
            await sleep(700)
            await shot('code-group-player')
            await vscode.commands.executeCommand('workbench.action.closeAllEditors')

            view = await open('code-resources', 'CodeResources.Start')
            await go(view, 'resources-2')
            check(said(view, 'ResourceBarGoldText') === '1234' && said(view, 'ResourceBarLumberText') === '567', 'gold and lumber as the code sets them')
            await go(view, 'resources-8')
            check(said(view, 'ResourceBarSupplyText') === '75/50' && said(view, 'ResourceBarUpkeepText').includes('Low'), 'food over its cap, the upkeep low')
            await shot('code-resources')
            await vscode.commands.executeCommand('workbench.action.closeAllEditors')
        }},
        {name: 'code-units', run: async () => {
            log('Console: what a map\'s code asks of its units, is told as one is selected (wc3-run\'s code-units)')
            const dir = path.join(__dirname, '../../../wc3-run/tests/maps/code-units')
            const own = vscode.Uri.file(path.join(dir, 'wc3.bni'))
            await vscode.commands.executeCommand('wc3.console.view', own)
            const view = api.consoleViews.get(own.fsPath)
            await until(() => view.data && view.movers.length, 'the console made, its functions listed', 60000)
            await view.said({type: 'mover', file: path.join(dir, 'src/tests.j'), name: 'CodeUnits.Start'})
            const said = name => view.data.nodes.find(n => n.name === name && n.made && !n.gone)?.draw.text ?? ''
            await until(() => said('CodeToldUnit1').includes('Footman'), 'its units told of')
            await vscode.commands.executeCommand('workbench.action.closeSidebar')
            view.panel.reveal()
            await sleep(1000)
            await view.post({type: 'test', name: '', unit: '1'})
            await until(() => said('CodeToldPicked') === ' s1p01' && view.data.picked === 1, 'another selected: its triggers told, the panel its')
            await view.post({type: 'test', name: '', unit: '2'})
            await until(() => said('CodeToldPicked').endsWith(' d1p01 s2p01') && view.data.picked === 2, 'another again')
            await sleep(500)
            await shot('code-units')
            // The code selects one itself, a second on.
            for (let i = 0; i < 30 && view.data.picked !== 5; i++) {
                const was = view.data.moves.time
                await view.post({type: 'test', name: '', press: 'next'})
                await until(() => view.data.moves.time > was, 'gone on to the next')
            }
            check(view.data.picked === 5, 'the code\'s own selected: its panel shown')
            await sleep(500)
            await shot('code-units-own')
            await vscode.commands.executeCommand('workbench.action.closeAllEditors')
        }},
        {name: 'code-player', run: async () => {
            log('Console: what a map\'s triggers are told by the player (wc3-run\'s code-player): keys, chat, a dialog')
            const dir = path.join(__dirname, '../../../wc3-run/tests/maps/code-player')
            const own = vscode.Uri.file(path.join(dir, 'wc3.bni'))
            await vscode.commands.executeCommand('wc3.console.view', own)
            const view = api.consoleViews.get(own.fsPath)
            await until(() => view.data && view.movers.length, 'the console made, its functions listed', 60000)
            await view.said({type: 'mover', file: path.join(dir, 'src/tests.j'), name: 'CodePlayer.Start'})
            const node = name => view.data.nodes.find(n => n.name === name && n.made && !n.gone)
            const said = name => node(name)?.draw.text ?? ''
            await until(() => said('CodeToldVariable').endsWith(' end'), 'its frames made, its variables\' triggers run')
            await vscode.commands.executeCommand('workbench.action.closeSidebar')
            view.panel.reveal()
            await sleep(1000)
            check(node('CodeWindow').shown, 'its window shown')
            await view.post({type: 'test', name: '', key: 'Escape'})
            await until(() => said('CodeToldKeys') === ' esc1' && !node('CodeWindow').shown, 'Esc pressed: the window hidden')
            await view.post({type: 'test', name: '', key: 'ArrowLeft'})
            await until(() => said('CodeToldKeys').endsWith('left1 left^1'), 'an arrow, down and up')
            await view.post({type: 'test', name: '', chat: 'say -MENU'})
            await until(() => said('CodeToldPart').startsWith(' [say -MENU|-m]') && !said('CodeToldExact'), 'said in the chat')
            await view.post({type: 'test', name: '', link: 'chat "-menu" exactly'})
            await until(() => said('CodeToldExact') === ' x1[-menu|-menu]', 'said by its button')
            for (let i = 0; i < 20 && !view.data.moves.dialogs.length; i++) {
                const was = view.data.moves.time
                await view.post({type: 'test', name: '', press: 'next'})
                await until(() => view.data.moves.time > was, 'gone on to the next')
            }
            await sleep(500)
            await shot('code-player-dialog')
            await view.post({type: 'test', name: '', link: 'Yes'})
            await until(() => said('CodeToldDialog') === ' d1011 y00' && !view.data.moves.dialogs.length, 'the dialog\'s button clicked')
            await sleep(500)
            await shot('code-player')
            await vscode.commands.executeCommand('workbench.action.closeAllEditors')
        }},
        {name: 'code-waits', run: async () => {
            log('Console: what a map\'s code does after its waits (wc3-run\'s code-waits): the next one by its button, the time run')
            const dir = path.join(__dirname, '../../../wc3-run/tests/maps/code-waits')
            const own = vscode.Uri.file(path.join(dir, 'wc3.bni'))
            await vscode.commands.executeCommand('wc3.console.view', own)
            const view = api.consoleViews.get(own.fsPath)
            await until(() => view.data && view.movers.length, 'the console made, its functions listed', 60000)
            await view.said({type: 'mover', file: path.join(dir, 'src/tests.j'), name: 'CodeWaits.Start'})
            const said = name => view.data.nodes.find(n => n.name === name && n.made && !n.gone)?.draw.text
            await until(() => said('CodeToldOrder') !== undefined, 'its frames made')
            await vscode.commands.executeCommand('workbench.action.closeSidebar')
            view.panel.reveal()
            await sleep(1000)
            const next = async () => {
                const was = view.data.moves.time
                await view.post({type: 'test', name: 'CodeBar', press: 'next'})
                await until(() => view.data.moves.time > was, 'gone on to the next')
            }
            await next()
            check(said('CodeToldOrder') === ' a c' && view.data.moves.timers[0].wait, `stopped at its wait, who ran it gone on: ${said('CodeToldOrder')}`)
            await shot('code-waits-stopped')
            for (let i = 0; i < 20 && !/b$/.test(said('CodeToldOrder')); i++) await next()
            check(said('CodeToldOrder') === ' a c a2 b', `the next action after: ${said('CodeToldOrder')}`)
            await view.post({type: 'test', name: 'CodeBar', press: 'run'})
            await until(() => !view.data.moves.timers.length, 'the time run till nothing waits', 30000)
            check(said('CodeToldKept') === ' in1 7 value1 10 h2 2 n5 n0 end', `all done: ${said('CodeToldKept')}`)
            await shot('code-waits')
            await vscode.commands.executeCommand('workbench.action.closeAllEditors')
        }},
        {name: 'code-hashtables', run: async () => {
            log('Console: what a map\'s code keeps in hashtables by its buttons\' handles (wc3-run\'s code-hashtables)')
            const dir = path.join(__dirname, '../../../wc3-run/tests/maps/code-hashtables')
            const own = vscode.Uri.file(path.join(dir, 'wc3.bni'))
            await vscode.commands.executeCommand('wc3.console.view', own)
            const view = api.consoleViews.get(own.fsPath)
            await until(() => view.data && view.movers.length, 'the console made, its functions listed', 60000)
            await view.said({type: 'mover', file: path.join(dir, 'src/tests.j'), name: 'CodeHashtables.Start'})
            const find = name => view.data.nodes.find(n => n.name === name && n.made && !n.gone)
            await until(() => find('CodeButtonTwo'), 'the buttons made')
            await vscode.commands.executeCommand('workbench.action.closeSidebar')
            view.panel.reveal()
            await sleep(1000)
            const width = name => { const r = find(name).rect; return Math.abs(r[2] - r[0]) }
            check(Math.abs(width('CodeBarTwo') - 0.02) < 1e-4, 'its bar as it\'s made')
            for (const n of [1, 2]) {
                await view.post({type: 'test', name: 'CodeButtonTwo', play: true})
                await until(() => find('CodeToldClicked').draw.text.endsWith(`Two${n}`), `clicked ${n}: its own name and count`)
            }
            check(Math.abs(width('CodeBarTwo') - 0.08) < 1e-4 && Math.abs(width('CodeBarOne') - 0.02) < 1e-4, 'its own bar grown')
            await shot('code-hashtables')
            await vscode.commands.executeCommand('workbench.action.closeAllEditors')
        }},
        {name: 'code-timers', run: async () => {
            log('Console: the timers a map\'s code starts (wc3-run\'s code-timers): those of 0 fired, the next one by its button, the time run')
            const dir = path.join(__dirname, '../../../wc3-run/tests/maps/code-timers')
            const own = vscode.Uri.file(path.join(dir, 'wc3.bni'))
            await vscode.commands.executeCommand('wc3.console.view', own)
            const view = api.consoleViews.get(own.fsPath)
            await until(() => view.data && view.movers.length, 'the console made, its functions listed', 60000)
            check(view.movers.some(m => m.name === 'CodeTimers.Start'), `one that only starts a timer is there: ${view.movers.map(m => m.name)}`)
            await view.said({type: 'mover', file: path.join(dir, 'src/tests.j'), name: 'CodeTimers.Start'})
            const find = name => view.data.nodes.find(n => n.name === name && n.made && !n.gone)
            const order = () => find('CodeToldOrder').draw.text
            check(order() === ' z w x', `those of 0 fired: ${order()}`)
            await vscode.commands.executeCommand('workbench.action.closeSidebar')
            view.panel.reveal()
            await sleep(1000)
            for (let i = 0; i < 12 && !/p1/.test(order()); i++) {
                const was = view.data.moves.time
                await view.post({type: 'test', name: 'CodeMover', press: 'next'})
                await until(() => view.data.moves.time > was, 'the next timer fired')
            }
            check(order() === ' z w x p1', `one by one: ${order()}`)
            check(view.played.length === 1, 'the time is one thing done')
            await view.post({type: 'test', name: 'CodeMover', press: 'run'})
            await until(() => view.data.moves.time > 1.5, 'the time run')
            await shot('code-timers')
            const [l] = find('CodeMover').rect
            check(Math.abs(l - 0.25) < 1e-4 && order() === ' z w x p1 p2 p3 a b p4', `fired: ${l}, ${order()}`)
            await view.post({type: 'test', name: 'CodeMover', press: 'run'})
            await sleep(500)
            await view.said({type: 'over'})
            await until(() => order() === ' z w x' && view.data.moves.time < 0.01, 'started over')
            await vscode.commands.executeCommand('workbench.action.closeAllEditors')
        }},
        {name: 'code-events', run: async () => {
            log('Console: the frames a map\'s code makes clicked, turned, typed in: its triggers run (wc3-run\'s code-events); the text changed, done again by it')
            const dir = path.join(__dirname, '../../../wc3-run/tests/maps/code-events')
            const own = vscode.Uri.file(path.join(dir, 'wc3.bni'))
            await vscode.commands.executeCommand('wc3.console.view', own)
            const view = api.consoleViews.get(own.fsPath)
            await until(() => view.data && view.movers.length, 'the console made, its functions listed', 60000)
            const file = path.join(dir, 'src/tests.j')
            await view.said({type: 'mover', file, name: 'CodeEvents.Make'})
            const find = name => view.data.nodes.find(n => n.name === name && n.made && !n.gone)
            const text = name => view.data.nodes.find(n => view.data.nodes[n.parent] === find(name) && n.part === 'ButtonText').draw.text
            await vscode.commands.executeCommand('workbench.action.closeSidebar')
            view.panel.reveal()
            await sleep(1500)
            const click = name => view.post({type: 'test', name, play: true})
            await click('CodeCount')
            await click('CodeCount')
            await until(() => text('CodeCount') === 'Clicked 2', 'clicked twice')
            await click('CodeToggle')
            await until(() => !find('CodePanel').shown, 'a panel hidden by a click')
            await click('CodeToggle')
            await until(() => find('CodePanel').shown, 'shown again')
            await click('CodeOpen')
            await until(() => find('CodeClose'), 'a window made by a click')
            await click('CodeClose')
            await until(() => !find('CodeWindow'), 'closed by its own button')
            await click('CodeOpen')
            await until(() => find('CodeClose'), 'made again')
            await click('CodeCheck')
            await click('CodeOnce')
            await until(() => /once/.test(find('CodeToldLog').draw.text), 'a button that turns itself off')
            // Its thumb pulled: each value told.
            const bar = find('CodeSlide').rect
            await view.post({type: 'test', name: 'CodeSlide', pull: [bar[0] + (bar[2] - bar[0]) / 2, (bar[1] + bar[3]) / 2]})
            await until(() => find('CodeSlide').bar.value > 45, 'the slider pulled')
            await until(() => /CodeSlide:13:[45]/.test(find('CodeToldLog').draw.text), `told: ${find('CodeToldLog').draw.text}`)
            const count = view.played.length
            check(view.data.moves.played.filter(p => p.act !== 'start').length === count && count >= 10, `all that's done said: ${view.data.moves.played.map(p => `${p.frame} ${p.act}`)}`)
            // The trigger's function typed, not saved: what's done is done by it.
            const document = await view.code()
            const was = document.getText()
            const edit = new vscode.WorkspaceEdit()
            edit.replace(document.uri, new vscode.Range(0, 0, document.lineCount, 0), was.replace('"Clicked "', '"Times: "'))
            await vscode.workspace.applyEdit(edit)
            await until(() => text('CodeCount') === 'Times: 2', 'the text typed, the clicks done by it')
            await vscode.commands.executeCommand('workbench.action.maximizeEditorHideSidebar')
            view.panel.reveal()
            await sleep(1500)
            await shot('code-events')
            await view.said({type: 'play', act: {frame: 'CodeEdit#1', act: 'text', text: 'typed'}})
            await view.post({type: 'test', name: 'CodeEdit'})
            await sleep(500)
            await shot('code-events-waits')
            await view.said({type: 'over'})
            await until(() => text('CodeCount') === 'CodeCount' && !find('CodeWindow') && view.data.moves.played.length === 1, 'started over')
            const back = new vscode.WorkspaceEdit()
            back.replace(document.uri, new vscode.Range(0, 0, document.lineCount, 0), was)
            await vscode.workspace.applyEdit(back)
            await vscode.commands.executeCommand('workbench.action.files.revert')
            await vscode.commands.executeCommand('workbench.action.closeAllEditors')
        }},
        {name: 'code-frames', run: async () => {
            log('Console: the frames a function of the map\'s code makes, with no game: wc3-run\'s test map\'s (its pictures from the game: tests/maps/fdf-models.sh <game> <out> code-frames), compared by eye; the text changed followed, a frame dragged written in it')
            const dir = path.join(__dirname, '../../../wc3-run/tests/maps/code-frames')
            const own = vscode.Uri.file(path.join(dir, 'wc3.bni'))
            await vscode.commands.executeCommand('wc3.console.view', own)
            const view = api.consoleViews.get(own.fsPath)
            check(!!view, 'the view "Console" open')
            await until(() => view.data && view.movers.length, 'the console made, its functions listed', 60000)
            check(view.movers.some(m => m.name === 'CodeFramesTests.MakePanel'), `the functions: ${view.movers.map(m => m.name)}`)
            const file = path.join(dir, 'src/tests.j')
            const show = name => view.said({type: 'mover', file, name: `CodeFramesTests.${name}`})
            const made = () => view.data.nodes.filter(n => n.made && !n.gone)
            const find = name => made().find(n => n.name === name)
            // The TOC another function loads is read.
            await show('MakePanel')
            check(made().filter(n => n.name === 'CodeRow').length === 3 && !view.data.moves.notes.length, `its frames alone: ${made().length}, ${JSON.stringify(view.data.moves.notes)}`)
            await show('Init')
            check(made().length > 40 && view.data.moves.notes.length === 7 && /under the world/.test(view.data.moves.notes[0].message) && view.data.moves.notes.slice(1, 4).every(n => /of one level/.test(n.message)) && /^CONTROL/.test(view.data.moves.notes[4].message), `all the map makes: ${made().length}, ${JSON.stringify(view.data.moves.notes)}`)
            check(find('CodeIn').draw.light && !find('CodeCleared').draw.light && !find('CodeDark').draw.light, 'the lights: a parent\'s, one cleared, none')
            await vscode.commands.executeCommand('workbench.action.closeSidebar')
            view.panel.reveal()
            await sleep(500)
            await vscode.commands.executeCommand('workbench.action.maximizeEditorHideSidebar')
            await sleep(4000)
            const full = find('CodeAreaFull').draw.lines
            check(full.under === 0 && full.more === 6 && find('CodeAreaEarly').draw.lines.under === 1 && find('CodeAreaFirst').draw.lines.under === 5, 'text areas scrolled by the code')
            // The wheel's turn over one, another's bar pulled: to 0.56 of
            // it, so 3 of 5 lines under, "Line 3" the first.
            const before = (await view.code()).getText()
            await view.post({type: 'test', name: 'CodeAreaFull', wheel: 4})
            await view.post({type: 'test', name: 'CodeAreaLate', pull: [0.78, 0.518]})
            // Sliders', to where the game was pulled (tests/maps/fdf-models.sh,
            // ALSO): 0.4065, by steps 8, upright 0.5; by FDF's steps 9, 9, 0, 8.
            await view.post({type: 'test', name: 'CodeSliderSteps', pull: [0.36, 0.298]})
            await view.post({type: 'test', name: 'CodeStepThree', pull: [0.375, 0.359]})
            await view.post({type: 'test', name: 'CodeStepMinus', pull: [0.375, 0.184]})
            await view.post({type: 'test', name: 'CodeStepUpright', pull: [0.611, 0.2725]})
            await view.post({type: 'test', name: 'CodeStepNone', pull: [0.515, 0.184]})
            await view.post({type: 'test', name: 'CodeSlider', pull: [0.33, 0.334]})
            await view.post({type: 'test', name: 'CodeScroll', pull: [0.446, 0.3]})
            await sleep(300)
            check((await view.code()).getText() === before, 'the code is as it was')
            await sleep(500)
            await shot('code-frames')
            const document = await view.code()
            const was = document.getText()
            // A struct's method: its struct's instances' frames.
            check(view.movers.some(m => m.name === 'CodeFramesTests.Titled.title'), 'the structs\' methods listed')
            await show('Icons.make')
            check(made().map(n => n.name).join() === 'CodeIcon,CodeTitled,CodeTitledText', `by the structs: ${made().map(n => n.name)}`)
            const [x] = find('CodeIcon').rect
            await view.post({type: 'test', name: 'CodeIcon', by: [0.02, 0], hold: [1, 1, 1, 1]})
            await until(() => Math.abs(find('CodeIcon').rect[0] - x - 0.02) < 1e-4, 'a field\'s frame dragged')
            check(document.getText().includes('all[1].frame, FRAMEPOINT_TOPLEFT, 0.1, 0.0)'), 'its number changed in the method')
            await show('Init')
            // Typed, not saved.
            const type = async (from, to) => {
                const at = document.getText().indexOf(from)
                const edit = new vscode.WorkspaceEdit()
                edit.replace(document.uri, new vscode.Range(document.positionAt(at), document.positionAt(at + from.length)), to)
                await vscode.workspace.applyEdit(edit)
            }
            await type('0xFFFF0000, 0)', '0xFF4040FF, 0xFF404040)')
            await until(() => find('CodeRed').draw.light.color[2] === 1, 'the light\'s colour as typed')
            // Dragged: the numbers the function's helper is given.
            const [l] = find('CodeFace').rect
            await view.post({type: 'test', name: 'CodeFace', by: [0.02, -0.01], hold: [1, 1, 1, 1]})
            await until(() => Math.abs(find('CodeFace').rect[0] - l - 0.02) < 1e-4, 'the model dragged')
            check(document.getText().includes('FACE, 0.35, 0.46)'), 'the call\'s own numbers changed')
            await view.post({type: 'test', name: 'CodeScaledText', by: [0.015, 0], hold: [1, 1, 1, 1]})
            await until(() => document.getText().includes('FRAMEPOINT_TOPLEFT, 0.02, -0.01)'), 'a scaled frame\'s: as many times less')
            // An FDF file it's made of, typed, not saved.
            const fdf = await vscode.workspace.openTextDocument(vscode.Uri.file(path.join(dir, 'map/UI/Code.fdf')))
            const fdfWas = fdf.getText()
            const wide = () => find('CodeRow').rect[2] - find('CodeRow').rect[0]
            check(Math.abs(wide() - 0.1) < 1e-4, 'a row as its file has it')
            const row = new vscode.WorkspaceEdit()
            const at = fdfWas.indexOf('Width 0.1,')
            row.replace(fdf.uri, new vscode.Range(fdf.positionAt(at), fdf.positionAt(at + 10)), 'Width 0.15,')
            await vscode.workspace.applyEdit(row)
            await until(() => Math.abs(wide() - 0.15) < 1e-4, 'the row as its file is typed, not saved')
            await vscode.window.showTextDocument(fdf)
            await vscode.commands.executeCommand('workbench.action.files.revert')
            await until(() => Math.abs(wide() - 0.1) < 1e-4, 'and put back')
            await sleep(1000)
            await shot('code-frames-dragged')
            await vscode.window.showTextDocument(document)
            await vscode.commands.executeCommand('workbench.action.files.revert')
            check(document.getText() === was, 'put back')
            view.panel.dispose()
        }},
        {name: 'edit-ui', run: async () => {
            log('Edit UI: the game started with the layers view and the tab of its frames; changes made in the game (shown, text, textures, a model, points) from the tab\'s session and through the bridge (the MCP tools\' ui.*), the code of them, a frame picked in the layers view selected in the tab, one dragged there, one resized by a corner there, one by a side, a frame\'s changes undone.')
            const ui = api.uiEditor
            // The game out of sight, and begun once loaded: there's nobody to press a key.
            const env = ui.env
            ui.env = async () => ({...await env.call(ui), WC3RUN_BACKGROUND: '1'})
            fs.writeFileSync(manifest.fsPath, fs.readFileSync(manifest.fsPath, 'utf8').replace('[build]\n', '[build]\npress_key=0\n'))
            // The MCP server itself (`wc3 mcp`): its ui_* tools.
            const mcp = async calls => new Promise((resolve, reject) => {
                const {spawn} = require('child_process')
                const child = spawn(binary(), ['mcp'], {env: {...process.env, WC3_BRIDGE: require('../bridge').bridgeAddress()}})
                let out = ''
                const answers = []
                child.stdout.on('data', d => {
                    out += d
                    let at
                    while ((at = out.indexOf('\n')) >= 0) {
                        const m = JSON.parse(out.slice(0, at))
                        out = out.slice(at + 1)
                        if (m.id >= 2) answers.push(m.result)
                        if (answers.length === calls.length) { child.kill(); resolve(answers) }
                    }
                })
                child.on('error', reject)
                child.stdin.write(JSON.stringify({jsonrpc: '2.0', id: 1, method: 'initialize', params: {protocolVersion: '2024-11-05', capabilities: {}, clientInfo: {name: 'e2e', version: '0'}}}) + '\n')
                calls.forEach(([name, args], i) => child.stdin.write(JSON.stringify({jsonrpc: '2.0', id: i + 2, method: 'tools/call', params: {name, arguments: args}}) + '\n'))
            })
            // Started by the tool: answered once the map's own interface is there.
            const [started] = await mcp([['ui_start', {path: root}]])
            log(`  ui_start: ${started.content[0].text}`)
            check(!started.isError && JSON.parse(started.content[0].text).state === 'game' && ui.frames.some(f => f.name === 'AllianceTitle'), 'ui_start answered in the game, the map\'s frames there')
            check(!!ui.panel, 'the tab "Edit UI" open')
            const by = name => ui.frames.find(f => f.name === name)
            await until(() => /^\d+$/.test(by('ResourceBarGoldText')?.text ?? '') && by('AllianceTitle'), 'the game\'s frames in the game', 180000)
            log(`  ${ui.frames.length} frames; ${ui.status}`)
            // From the tab's session.
            const bar = await ui.set(by('UpperButtonBarFrame').id, {visible: false})
            check(bar.visible === false, 'UpperButtonBarFrame hidden in the game')
            const title = await ui.set(by('AllianceTitle').id, {text: 'Edited |cffffcc00here|r'})
            check(title.text === 'Edited |cffffcc00here|r', `AllianceTitle's text: ${JSON.stringify(title.text)}`)
            // Textures: a backdrop's background, a texture region's file
            // (`.blp` by itself), a missing file refused.
            const backdrop = ui.frames.find(f => f.class === 'CBackdropFrame' && f.name && f.textures.some(t => t.field === 'BackdropBackground' && t.file.includes('\\')))
            const footman = 'ReplaceableTextures\\CommandButtons\\BTNFootman'
            const drawn = await ui.set(backdrop.id, {textures: [{field: 'BackdropBackground', file: footman}]})
            check(drawn.textures.some(t => t.field === 'BackdropBackground' && t.file === `${footman}.blp`), `${backdrop.name}'s background: ${JSON.stringify(drawn.textures)}`)
            const tile = ui.frames.find(f => f.class === 'CSimpleTexture' && /HumanUITile01/i.test(f.textures[0]?.file ?? ''))
            const grunt = 'ReplaceableTextures\\CommandButtons\\BTNGrunt.blp'
            const tiled = await ui.set(tile.id, {textures: [{field: 'File', file: grunt}]})
            check(tiled.textures[0]?.file === grunt, `ConsoleUI's first tile: ${JSON.stringify(tiled.textures)}`)
            const missing = await ui.set(tile.id, {textures: [{field: 'File', file: 'No\\Such\\File.blp'}]}).then(() => '', e => e.message)
            check(missing.includes('no such texture'), `a missing texture refused: ${missing}`)
            check(ui.byId.get(tile.id).textures[0]?.file === grunt, 'the tile kept as it was')
            // A sprite's model (one of the UI's), a missing one refused.
            const sprite = ui.frames.find(f => f.class === 'CSpriteFrame' && f.model)
            const logo = 'UI\\Glues\\MainMenu\\WarCraftIIILogo\\WarCraftIIILogo.mdl'
            log(`  ${sprite.name ?? `0x${sprite.id.toString(16)}`}'s model: ${sprite.model}`)
            const modelled = await ui.set(sprite.id, {model: logo})
            check(modelled.model === logo, `its model now: ${modelled.model}`)
            const noModel = await ui.set(sprite.id, {model: 'No\\Such\\Model.mdl'}).then(() => '', e => e.message)
            check(noModel.includes('no such model') && ui.byId.get(sprite.id).model === logo, `a missing model refused: ${noModel}`)
            // Through the bridge, as the MCP server asks.
            const ask = req => new Promise((resolve, reject) => {
                const net = require('net')
                const s = net.connect(require('../bridge').bridgeAddress())
                let buf = ''
                s.on('data', d => { buf += d; if (buf.includes('\n')) { s.end(); const r = JSON.parse(buf); r.error ? reject(new Error(r.error)) : resolve(r) } })
                s.on('error', reject)
                s.write(JSON.stringify(req) + '\n')
            })
            const before = by('ResourceBarFrame').rect
            const moved = await ask({op: 'ui.set', frame: 'ResourceBarFrame', points: [{point: 'TOPRIGHT', to: 'ConsoleUI', toPoint: 'TOPRIGHT', x: -0.1, y: -0.05}]})
            log(`  ResourceBarFrame: ${JSON.stringify(before)} -> ${JSON.stringify(moved.frame.rect)}, ${JSON.stringify(moved.frame.points)}`)
            check(Math.abs(moved.frame.rect[2] - 0.7) < 0.001 && Math.abs(moved.frame.rect[3] - 0.55) < 0.001, 'ResourceBarFrame moved (its right 0.7, its top 0.55)')
            const found = await ask({op: 'ui.frames', find: 'ResourceBarGold'})
            check(found.frames.some(f => f.name === 'ResourceBarGoldText'), `ui.frames finds: ${found.frames.map(f => f.name).join(', ')}`)
            const made = await ask({op: 'ui.code'})
            log(`  JASS:\n${made.jass}`)
            check(made.jass.includes('call BlzFrameSetVisible(f, false)') && made.jass.includes('BlzGetFrameByName("UpperButtonBarFrame", 0)') && made.jass.includes('BlzFrameSetPoint(f, FRAMEPOINT_TOPRIGHT, BlzGetFrameByName("ConsoleUI", 0), FRAMEPOINT_TOPRIGHT, -0.1, -0.05)') && made.jass.includes('BlzFrameSetText(f, "Edited |cffffcc00here|r")'), 'the JASS of the changes')
            check(made.fdf.includes('Frame "SIMPLEFRAME" "ResourceBarFrame" {') || made.fdf.includes('"ResourceBarFrame" {'), 'the FDF of them')
            const questsWas = by('UpperButtonBarQuestsButton').visible
            const [one, hidden, madeByMcp] = await mcp([['ui_frames', {frame: 'ResourceBarFrame'}], ['ui_set', {frame: 'UpperButtonBarQuestsButton', visible: false}], ['ui_code', {}]])
            log(`  ui_frames: ${one.content[0].text.slice(0, 300)}`)
            check(!one.isError && JSON.parse(one.content[0].text).frame.points[0].to === 'ConsoleUI', 'wc3 mcp\'s ui_frames: ResourceBarFrame\'s point to ConsoleUI')
            check(!hidden.isError && JSON.parse(hidden.content[0].text).frame.visible === false && JSON.parse(hidden.content[0].text).frame.shown === false, 'wc3 mcp\'s ui_set: UpperButtonBarQuestsButton hidden')
            check(!madeByMcp.isError && madeByMcp.content[0].text.includes('BlzGetFrameByName("UpperButtonBarQuestsButton", 0)'), 'wc3 mcp\'s ui_code: its change too')
            check(madeByMcp.content[0].text.includes(`call BlzFrameSetTexture(f, "ReplaceableTextures\\\\CommandButtons\\\\BTNFootman", 0, true)`), 'the JASS of the background')
            check(madeByMcp.content[0].text.includes('BTNGrunt.blp'), 'the FDF of the tile')
            check(madeByMcp.content[0].text.includes('WarCraftIIILogo.mdl'), 'the code of the model')
            await shot('edit-ui-changed')
            // A pick in the layers view selects in the tab.
            ui.gesture(by('ConsoleUI').id)
            await until(() => ui.byId.get(ui.selected)?.name === 'ConsoleUI', 'ConsoleUI picked in the layers view, selected in the tab', 20000)
            check(true, 'the layers view\'s pick selected in the tab')
            // A drag in the layers view to the right: ConsoleUI's points moved as
            // much, a change of the tab's.
            const consoleId = by('ConsoleUI').id
            ui.gesture(consoleId, {by: [60, 0]})
            await until(() => ui.changes.get(consoleId)?.points, 'ConsoleUI dragged in the layers view', 60000)
            const was = ui.before.get(consoleId).points, now = ui.changes.get(consoleId).points
            log(`  ConsoleUI: ${JSON.stringify(was)} -> ${JSON.stringify(now)}`)
            const dx = now[0].x - was[0].x
            check(dx > 0.01 && now.every((p, i) => Math.abs(p.x - was[i].x - dx) < 1e-4 && Math.abs(p.y - was[i].y - (now[0].y - was[0].y)) < 1e-4 && p.to === was[i].to), `ConsoleUI dragged: each point moved by ${dx.toFixed(4)}, set to the same`)
            await until(() => Math.abs(by('ConsoleUI').rect[0] - dx) < 0.01, 'the game\'s tree showing it moved', 20000)
            check(require('../ui-editor').code(ui.byId, ui.changes).jass.includes('BlzGetFrameByName("ConsoleUI", 0)'), 'the drag in the JASS')
            // Resized by a corner (its BOTTOMRIGHT
            // handle dragged once it's selected): the
            // corner across kept, its size its own.
            const bar2 = by('ResourceBarFrame')
            const [l0, b0, r0, t0] = bar2.rect, size0 = bar2.size
            ui.select(bar2.id)
            ui.gesture(bar2.id, {handle: 'BOTTOMRIGHT', by: [60, 40]})
            await until(() => ui.changes.get(bar2.id)?.size, 'ResourceBarFrame resized in the layers view', 60000)
            await until(() => by('ResourceBarFrame').rect[2] !== r0, 'the game\'s tree showing it resized', 20000)
            const [l1, b1, r1, t1] = by('ResourceBarFrame').rect
            log(`  ResourceBarFrame: [${bar2.rect}] ${JSON.stringify(size0)} -> [${l1},${b1},${r1},${t1}] ${JSON.stringify(ui.changes.get(bar2.id).size)}, ${JSON.stringify(ui.changes.get(bar2.id).points)}`)
            check(Math.abs(l1 - l0) < 2e-3 && Math.abs(t1 - t0) < 2e-3 && r1 > r0 + 0.01 && b1 < b0 - 0.005, 'ResourceBarFrame resized by its BOTTOMRIGHT corner: its TOPLEFT kept')
            const size1 = ui.changes.get(bar2.id).size
            check(Math.abs(size1[0] - (r1 - l1)) < 2e-3 && Math.abs(size1[1] - (t1 - b1)) < 2e-3, `its size the new one's: ${size1}`)
            // Resized by a side (RIGHT):
            // that edge alone, the others kept.
            const menu = by('UpperButtonBarMenuButton')
            const [ml, mb, mr, mt] = menu.rect
            ui.select(menu.id)
            ui.gesture(menu.id, {handle: 'RIGHT', by: [120, 0]})
            await until(() => ui.changes.get(menu.id)?.size, 'UpperButtonBarMenuButton resized by its right side', 60000)
            await until(() => by('UpperButtonBarMenuButton').rect[2] !== mr, 'the game\'s tree showing it', 20000)
            const [nl, nb, nr, nt] = by('UpperButtonBarMenuButton').rect
            log(`  UpperButtonBarMenuButton: [${menu.rect}] ${JSON.stringify(menu.size)} -> [${nl},${nb},${nr},${nt}] ${JSON.stringify(ui.changes.get(menu.id).size)}`)
            check(Math.abs(nl - ml) < 2e-3 && Math.abs(nb - mb) < 2e-3 && Math.abs(nt - mt) < 2e-3 && nr > mr + 0.01, 'UpperButtonBarMenuButton\'s right side moved, its left, top and bottom kept')
            check(Math.abs(ui.changes.get(menu.id).size[1] - menu.size[1]) < 1e-4, 'its height kept')
            await shot('edit-ui-resized')
            await shot('edit-ui-picked')
            await ui.revert(by('UpperButtonBarFrame').id)
            check(by('UpperButtonBarFrame').visible === true && !ui.changes.has(by('UpperButtonBarFrame').id), 'UpperButtonBarFrame\'s change undone: shown again')
            // The game seen and pressed, its changes undone (the MCP tools).
            check(by('ResourceBarGoldText') && ui.state === 'game', `where the game is: ${ui.state}`)
            const png = path.join(root, 'game.png')
            const [seen, inBar, way, all] = await mcp([['ui_shot', {to: png}], ['ui_frames', {under: 'ResourceBarFrame', limit: 2, offset: 1}], ['ui_frames', {frame: 'ORIGIN_FRAME_COMMAND_BUTTON 0'}], ['ui_undo', {}]])
            check(!seen.isError && seen.content[1]?.type === 'image' && fs.statSync(png).size > 10000, `ui_shot: ${seen.content[0].text}`)
            const part = JSON.parse(inBar.content[0].text)
            check(part.frames.length === 2 && part.next === 3 && part.count < 30, `ui_frames of a frame's: ${part.count}, a page of 2`)
            check(JSON.parse(way.content[0].text).frame.handle === 'BlzGetOriginFrame(ORIGIN_FRAME_COMMAND_BUTTON, 0)', 'an origin frame found by its name, its way said')
            check(!all.isError && ui.changes.size === 0 && by('UpperButtonBarQuestsButton').visible === questsWas, `ui_undo: ${all.content[0].text}; ${ui.changes.size} changes left, the Quests button shown ${by('UpperButtonBarQuestsButton').visible}, was ${questsWas}`)
            const menuBefore = by('EscMenuMainPanel') ? ui.shown(by('EscMenuMainPanel')) : false
            const [pressed] = await mcp([['ui_click', {frame: 'UpperButtonBarMenuButton'}]])
            check(!pressed.isError, `ui_click: ${pressed.content[0].text}`)
            await until(() => by('EscMenuMainPanel') && ui.shown(by('EscMenuMainPanel')) && !menuBefore, 'the menu opened by the click', 20000)
            await vscode.commands.executeCommand('workbench.action.terminal.killAll')
            await until(() => ui.status === 'the game closed', 'the game closed, said in the tab', 30000)
            ui.panel?.dispose()
        }},
        {name: 'publish', run: async () => {
            log('Publish to WarRaft and a map uploaded on the site: one way. The site makes the same post of both: <map></map>, the map\'s name its title, its preview and minimap; a version\'s title the map\'s and its version. Needs a WarRaft site (E2E_SITE, website-rs run with a Mongo) and a token made on it (E2E_SITE_TOKEN)')
            const site = process.env.E2E_SITE
            const token = process.env.E2E_SITE_TOKEN
            check(!!site && !!token, 'E2E_SITE and E2E_SITE_TOKEN given')
            await vscode.workspace.getConfiguration('wc3').update('warraft.url', site, vscode.ConfigurationTarget.Global)
            await api.warraft.setToken(token)
            const get = async route => (await fetch(`${site}/api/${route}`, {headers: {Authorization: `Bearer ${token}`, 'X-Lang': 'en'}})).json()
            fs.rmSync(path.join(root, 'README.md'), {force: true})
            const shape = p => ({map: p.text.includes('<map></map>'), title: p.title, preview: !!p.preview, minimap: !!p.minimap, tags: p.tags.map(t => t.id)})

            // From the editor.
            const first = await vscode.commands.executeCommand('wc3.publish', {manifest: manifest.fsPath, version: '1.0.0'})
            check(!!first?.post && first.post === first.mapPost, `the map's post made: ${JSON.stringify(first)}`)
            const fromEditor = (await get(`posts/${first.post}`)).post
            log(`  from the editor: ${JSON.stringify(shape(fromEditor))}`)
            check(fromEditor.text.includes('<map></map>') && fromEditor.title && fromEditor.tags.some(t => t.id === 'map'), 'a map\'s post: <map></map>, a title (the map\'s name), #map')
            check(fromEditor.preview || fromEditor.minimap, 'its pictures, taken out of the map by the site')

            // The same file uploaded on the site, a post of it alone.
            const bytes = fs.readFileSync(path.join(root, 'map.w3x'))
            const up = await (await fetch(`${site}/api/files`, {method: 'POST', headers: {Authorization: `Bearer ${token}`, 'X-Name': 'site.w3x', 'Content-Length': String(bytes.length)}, body: bytes})).json()
            check(!!up.id, `uploaded on the site: ${JSON.stringify(up).slice(0, 200)}`)
            const made = await (await fetch(`${site}/api/posts`, {method: 'POST', headers: {Authorization: `Bearer ${token}`, 'Content-Type': 'application/json'}, body: JSON.stringify({text: `<files>${up.id}</files>`})})).json()
            const fromSite = (await get(`posts/${made.id}`)).post
            log(`  from the site: ${JSON.stringify(shape(fromSite))}`)
            const a = shape(fromEditor), b = shape(fromSite)
            check(a.map === b.map && a.preview === b.preview && a.minimap === b.minimap && a.tags.join() === b.tags.join(), 'the same post of both (kind, pictures, tags)')

            // A version: answering it, its title the map's and the version.
            const second = await vscode.commands.executeCommand('wc3.publish', {manifest: manifest.fsPath, version: '1.1.0'})
            const v = (await get(`posts/${second.post}`)).post
            check(second?.mapPost === first.post && v.answers.includes(first.post) && v.title === `${fromEditor.title} 1.1.0` && !v.text.includes('<map></map>'), `version 1.1.0 answers it, titled "${v.title}", not a map's post`)
            await shot('published')
        }},
        {name: 'user-previews', run: async () => {
            log('A post\'s model previews from the MCP server (warraft_previews, post): the site hands out the post\'s models to its writer, the server downloads a user\'s with its textures, this extension draws it (the bridge\'s preview, previews.js), the still and animation kept on the model. Needs a WarRaft site (E2E_SITE), a post of a user\'s model without a preview (E2E_PREVIEW_POST), a home whose wc3/warraft.json has its writer\'s token for that site (E2E_HOME)')
            const site = process.env.E2E_SITE
            const post = process.env.E2E_PREVIEW_POST
            const home = process.env.E2E_HOME
            check(!!site && !!post && !!home, 'E2E_SITE, E2E_PREVIEW_POST and E2E_HOME given')
            const {bridgeAddress} = require('../bridge')
            const mcp = require('child_process').spawn(binary(), ['mcp'], {env: {...process.env, HOME: home, WC3_BRIDGE: bridgeAddress()}})
            let got = ''
            mcp.stdout.on('data', d => (got += d))
            mcp.stderr.on('data', d => log(`  mcp: ${String(d).trim()}`))
            const send = m => mcp.stdin.write(JSON.stringify({jsonrpc: '2.0', ...m}) + '\n')
            const answer = id => until(() => got.split('\n').filter(Boolean).map(l => JSON.parse(l)).find(m => m.id === id), `the MCP server's answer ${id}`, 300000)
            send({id: 1, method: 'initialize', params: {protocolVersion: '2025-06-18', capabilities: {}, clientInfo: {name: 'e2e', version: '0'}}})
            await answer(1)
            send({method: 'notifications/initialized'})
            // Called again while it hands out some (a pack's: 8 a call).
            let r = null
            let made = 0
            for (let id = 2; ; id++) {
                send({id, method: 'tools/call', params: {name: 'warraft_previews', arguments: {post, site}}})
                const got = await answer(id)
                const text = got.result?.content?.find(c => c.type === 'text')?.text ?? JSON.stringify(got)
                log(`  ${text.slice(0, 1500)}`)
                const models = got.result?.isError ? [] : JSON.parse(text).models
                made += models.filter(m => m.still).length
                r ??= got
                if (!models.length || models.every(m => !m.still)) break
            }
            mcp.kill()
            check(!r.result?.isError && r.result?.content?.some(c => c.type === 'image'), `made: ${made}, the first call's stills shown`)
            const p = (await (await fetch(`${site}/api/posts/${post}`)).json()).post
            check(!!p.preview, `the post has its preview now: ${p.preview?.url}`)
            await shot('user-previews')
        }},
        {name: 'map-info', editor: true, run: async () => {
            log('The map info: what a button, a choice or a typed id adds or takes out is shown at once, the focus on it as after a click; Ctrl+Shift+C: the game\'s view')
            const page = m => we.panel.webview.postMessage(m)
            const set = (field, value, bit) => page({type: 'mapInfo', action: 'set', field, value, bit})
            let info = null
            let at = null
            const heard = we.panel.webview.onDidReceiveMessage(m => {
                if (m.type === 'info') info = m.info
                if (m.type === 'cameraAt') at = m.cameraAt
            })
            const shown = list => info.shown.filter(f => f.startsWith(`${list}.`)).length
            page({type: 'mapInfo', action: 'open'})
            await until(() => info?.version, 'the info shown')
            await shot('map-info')
            for (const [list, value] of [['player', '11'], ['force', ''], ['unit_table', ''], ['item_table', '']]) {
                const was = shown(list)
                set(`${list}.add`, value)
                await until(() => shown(list) === was + 1, `${list} added: shown at once`)
                set(`${list}.${was}.remove`, '')
                await until(() => shown(list) === was, `${list} taken out: gone at once`)
                check(true, `${list}: added and taken out, each shown at once`)
            }
            set('techs.add', 'hfoo')
            await until(() => /hfoo/.test(info.techs), 'a tech added')
            await shot('map-info-changed')
            page({type: 'mapInfo', action: 'close'})
            page({type: 'constants', action: 'open'})
            await sleep(1500)
            await shot('constants')
            page({type: 'constants', action: 'close'})
            page({type: 'look', world: true, x: 0, y: 0, distance: 60, horizontal: 1, vertical: -0.3})
            await vscode.commands.executeCommand('wc3.editor.gameView')
            page({type: 'key', key: 'x', ms: 50})
            await until(() => at, 'the camera\'s place')
            const over = 1650 / 128 * Math.sin(56 * Math.PI / 180)
            check(Math.abs(at.over - over) < 0.5, `the game's height over the ground: ${at.over.toFixed(2)} cells of ${over.toFixed(2)}`)
            await shot('game-view')
            heard.dispose()
        }},
        {name: 'extract-local-inline', run: async () => {
            log('Refactor > Extract to Local, then Inline: an expression made a local and put back; a function inlined at its every call in two files and taken away')
            const dir = path.join(root, 'code')
            const bni = fs.readFileSync(manifest.fsPath, 'utf8')
            fs.rmSync(dir, {recursive: true, force: true})
            fs.mkdirSync(dir, {recursive: true})
            fs.writeFileSync(manifest.fsPath, `${bni}\n[code]\nsources=code\n`)
            const fa = path.join(dir, 'area.j'), fb = path.join(dir, 'use.j')
            const A = 'function Twice takes integer n returns integer\n    return n * 2\nendfunction\nfunction Area takes integer w, integer h returns integer\n    return Twice(w) * h + 1\nendfunction\n'
            fs.writeFileSync(fa, A)
            fs.writeFileSync(fb, 'function UseTwice takes nothing returns integer\n    return Twice(3)\nendfunction\n')
            const doc = await vscode.workspace.openTextDocument(fa)
            const editor = await vscode.window.showTextDocument(doc)
            const actions = async (range, kind) => {
                try { return await vscode.commands.executeCommand('vscode.executeCodeActionProvider', doc.uri, range, kind) ?? [] } catch { await sleep(500); return [] }
            }
            const expr = new vscode.Range(4, 11, 4, 23)
            const local = await until(async () => (await actions(expr, 'refactor.extract')).find(x => x.title === 'Extract to Local…'), 'Extract to Local offered', 60000)
            check(local.command?.arguments?.[2] === 'value', `offered, named ${local.command?.arguments?.[2]}`)
            editor.selection = new vscode.Selection(expr.start, expr.end)
            await vscode.commands.executeCommand('editor.action.refactor')
            await sleep(1200)
            await shot('refactor-menu-local')
            await vscode.commands.executeCommand('hideCodeActionWidget')
            const v = await vscode.commands.executeCommand('wc3.refactor.extractLocal', doc.uri, expr, undefined, 'area')
            check(v && !v.error && v.type === 'integer', `extracted: ${JSON.stringify(v && {type: v.type, error: v.error})}`)
            const made = 'function Area takes integer w, integer h returns integer\n    local integer area\n    set area = Twice(w) * h\n    return area + 1\nendfunction\n'
            check(doc.getText().includes(made), 'the local above, set before its statement')
            check(doc.getText(editor.selection) === 'area', `the cursor on its name: ${JSON.stringify(doc.getText(editor.selection))}`)
            // Inline it back.
            const at = new vscode.Range(6, 12, 6, 12)
            const back = await until(async () => (await actions(at, 'refactor.inline')).find(x => x.title === "Inline Local 'area'"), 'Inline Local offered', 30000)
            const r = await vscode.commands.executeCommand(back.command.command, ...back.command.arguments)
            check(r && !r.error && r.count === 1, `inlined: ${JSON.stringify(r && {count: r.count, error: r.error})}`)
            check(doc.getText() === A, 'as it was')
            // Every call of Twice, in both files, and Twice gone.
            const name = new vscode.Range(0, 11, 0, 11)
            editor.selection = new vscode.Selection(name.start, name.end)
            const all = await until(async () => (await actions(name, 'refactor.inline')).find(x => x.title === "Inline All Calls of 'Twice'"), 'Inline All Calls offered', 30000)
            await vscode.commands.executeCommand('editor.action.refactor')
            await sleep(1200)
            await shot('refactor-menu-inline')
            await vscode.commands.executeCommand('hideCodeActionWidget')
            const w = await vscode.commands.executeCommand(all.command.command, ...all.command.arguments)
            check(w && !w.error && w.count === 2 && w.removed, `all inlined: ${JSON.stringify(w && {count: w.count, removed: w.removed, kept: w.kept, error: w.error})}`)
            check(doc.getText() === 'function Area takes integer w, integer h returns integer\n    return w * 2 * h + 1\nendfunction\n', `area.j: ${JSON.stringify(doc.getText())}`)
            const other = await vscode.workspace.openTextDocument(fb)
            check(other.getText() === 'function UseTwice takes nothing returns integer\n    return 3 * 2\nendfunction\n', `use.j: ${JSON.stringify(other.getText())}`)
            await sleep(1500)
            const errors = () => [doc, other].flatMap(d => vscode.languages.getDiagnostics(d.uri)).filter(d => d.severity === vscode.DiagnosticSeverity.Error)
            await until(() => errors().length === 0 || null, 'no errors', 20000).catch(() => {})
            check(errors().length === 0, `no errors: ${JSON.stringify(errors().map(d => d.message))}`)
            await shot('inlined')
            await vscode.commands.executeCommand('workbench.action.files.revertAll').then(() => {}, () => {})
            await vscode.commands.executeCommand('workbench.action.closeAllEditors')
            fs.rmSync(dir, {recursive: true, force: true})
            fs.writeFileSync(manifest.fsPath, bni)
        }},
        {name: 'extract-function', run: async () => {
            log('Refactor > Extract to Function: lines selected made a function above, what they read its parameters, a value set and read after returned; a return among them greyed')
            const dir = path.join(root, 'code')
            const bni = fs.readFileSync(manifest.fsPath, 'utf8')
            fs.rmSync(dir, {recursive: true, force: true})
            fs.mkdirSync(dir, {recursive: true})
            fs.writeFileSync(manifest.fsPath, `${bni}\n[code]\nsources=code\n`)
            const file = path.join(dir, 'extract.j')
            fs.writeFileSync(file, 'globals\n    integer ExtractTotal = 0\nendglobals\nfunction ExtractScore takes integer kills, integer deaths returns integer\n    local integer score = 0\n    set score = kills * 3\n    set score = score - deaths\n    set ExtractTotal = ExtractTotal + score\n    return score\nendfunction\n')
            const doc = await vscode.workspace.openTextDocument(file)
            const editor = await vscode.window.showTextDocument(doc)
            const EXTRACT = vscode.CodeActionKind.RefactorExtract
            const actions = async (a, b) => {
                try { return await vscode.commands.executeCommand('vscode.executeCodeActionProvider', doc.uri, new vscode.Range(a, 0, b + 1, 0), EXTRACT.value) ?? [] } catch { await sleep(500); return [] }
            }
            const offered = await until(async () => (await actions(5, 7)).find(x => x.title === 'Extract to Function…'), 'Extract to Function offered', 60000)
            check(offered.command?.command === 'wc3.refactor.extractFunction' && offered.command.arguments[3] === 'ExtractScorePart', `offered, named ${offered.command?.arguments?.[3]}`)
            check(!(await actions(7, 8)).some(x => x.title === 'Extract to Function…'), 'with the return: not offered')
            editor.selection = new vscode.Selection(5, 0, 8, 0)
            await vscode.commands.executeCommand('editor.action.refactor')
            await sleep(1200)
            await shot('refactor-menu-extract')
            await vscode.commands.executeCommand('hideCodeActionWidget')
            const v = await vscode.commands.executeCommand('wc3.refactor.extractFunction', doc.uri, 5, 7, undefined, 'Tally')
            check(v && !v.error, `extracted: ${JSON.stringify(v && {params: v.params, returns: v.returns, error: v.error})}`)
            check(JSON.stringify(v.params) === '["kills","deaths"]' && v.returns === 'integer', 'takes kills and deaths, gives the score')
            const text = doc.getText()
            check(text.includes('function Tally takes integer kills, integer deaths returns integer\n    local integer score\n    set score = kills * 3\n    set score = score - deaths\n    set ExtractTotal = ExtractTotal + score\n    return score\nendfunction\n'), 'the function above')
            check(text.includes('    set score = Tally(kills, deaths)\n    return score\n'), 'called where the lines were')
            check(doc.getText(editor.selection) === 'Tally', `the cursor on the new name: ${JSON.stringify(doc.getText(editor.selection))}`)
            await sleep(1500)
            const errors = () => vscode.languages.getDiagnostics(doc.uri).filter(d => d.severity === vscode.DiagnosticSeverity.Error)
            await until(() => errors().length === 0 || null, 'no errors', 20000).catch(() => {})
            check(errors().length === 0, `no errors: ${JSON.stringify(errors().map(d => d.message))}`)
            await shot('extracted')
            await vscode.commands.executeCommand('workbench.action.files.revert')
            await vscode.commands.executeCommand('workbench.action.closeAllEditors')
            fs.rmSync(dir, {recursive: true, force: true})
            fs.writeFileSync(manifest.fsPath, bni)
        }},
        {name: 'move-to-file', run: async () => {
            log('Refactor > Move to File: a function, a global moved into another file of the project (one made too), what uses them as it was; inside a library, greyed with why')
            // The project's code: a folder of its own ([code] sources=), put back after.
            const dir = path.join(root, 'code')
            const bni = fs.readFileSync(manifest.fsPath, 'utf8')
            fs.rmSync(dir, {recursive: true, force: true})
            fs.mkdirSync(dir, {recursive: true})
            fs.writeFileSync(manifest.fsPath, `${bni}\n[code]\nsources=code\n`)
            const a = path.join(dir, 'move-a.j')
            const b = path.join(dir, 'move-b.j')
            const made = path.join(dir, 'moved', 'made.j')
            fs.writeFileSync(a, 'globals\n    integer MoveCount = 0\nendglobals\n// Counts one more.\nfunction MoveUp takes nothing returns nothing\n    set MoveCount = MoveCount + 1\nendfunction\nfunction MoveUser takes nothing returns nothing\n    call MoveUp()\nendfunction\nlibrary MoveLib\n    function MoveInLib takes nothing returns nothing\n    endfunction\nendlibrary\n')
            fs.writeFileSync(b, 'function MoveB takes nothing returns nothing\nendfunction\n')
            const doc = await vscode.workspace.openTextDocument(a)
            const editor = await vscode.window.showTextDocument(doc)
            const MOVE = vscode.CodeActionKind.RefactorMove
            // Asked again while the project loads: VS Code cancels one that waits too long.
            const actions = async line => {
                try { return await vscode.commands.executeCommand('vscode.executeCodeActionProvider', doc.uri, new vscode.Range(line, 0, line, 0), MOVE.value) ?? [] } catch { await sleep(500); return [] }
            }
            const at5 = await until(async () => (await actions(5)).find(x => x.title.startsWith('Move \'')), 'Move to File offered on MoveUp', 60000)
            check(at5.title === "Move 'MoveUp' to File…" && at5.command?.command === 'wc3.refactor.moveToFile', `offered: ${at5.title}`)
            // Greyed there (executeCodeActionProvider gives only those that can be done: the menu's picture shows it).
            check((await actions(11)).every(x => !x.title.startsWith('Move \'')), 'inside the library: nothing to move')
            editor.selection = new vscode.Selection(11, 10, 11, 10)
            await vscode.commands.executeCommand('editor.action.refactor')
            await sleep(1200)
            await shot('refactor-menu-in-library')
            await vscode.commands.executeCommand('hideCodeActionWidget')
            editor.selection = new vscode.Selection(4, 10, 4, 10)
            await vscode.commands.executeCommand('editor.action.refactor')
            await sleep(1200)
            await shot('refactor-menu')
            await vscode.commands.executeCommand('hideCodeActionWidget')
            const v = await vscode.commands.executeCommand('wc3.refactor.moveToFile', doc.uri, 'MoveUp', b)
            check(v && !v.error && v.lines === 4, `moved: ${JSON.stringify(v && {lines: v.lines, error: v.error})}`)
            const bDoc = await vscode.workspace.openTextDocument(b)
            check(bDoc.getText().endsWith('\n// Counts one more.\nfunction MoveUp takes nothing returns nothing\n    set MoveCount = MoveCount + 1\nendfunction\n'), 'into move-b.j with its comment')
            check(!doc.getText().includes('function MoveUp') && doc.getText().includes('call MoveUp()'), 'out of move-a.j, its call kept')
            const out = await vscode.commands.executeCommand('wc3.refactor.moveToFile', doc.uri, 'MoveCount', path.join(root, 'triggers', 'out.j'))
            check(out?.error?.includes('[code] sources='), `not out of the project's code: ${out?.error}`)
            const g = await vscode.commands.executeCommand('wc3.refactor.moveToFile', doc.uri, 'MoveCount', made)
            check(g && g.made && !g.error, `the global into a file made: ${JSON.stringify(g && {made: g.made, error: g.error})}`)
            await vscode.commands.executeCommand('workbench.action.files.saveAll')
            check(fs.readFileSync(made, 'utf8') === 'globals\n    integer MoveCount = 0\nendglobals\n', 'moved/made.j on disk')
            await vscode.window.showTextDocument(doc)
            await sleep(1500)
            const errors = () => [a, b, made].flatMap(f => vscode.languages.getDiagnostics(vscode.Uri.file(f))).filter(d => d.severity === vscode.DiagnosticSeverity.Error)
            await until(() => errors().length === 0 || null, `no errors: ${JSON.stringify(errors().map(d => d.message))}`, 20000).catch(() => {})
            check(errors().length === 0, `no errors in the three files (names found across them): ${JSON.stringify(errors().map(d => d.message))}`)
            await shot('moved')
            await vscode.commands.executeCommand('workbench.action.closeAllEditors')
            fs.rmSync(dir, {recursive: true, force: true})
            fs.writeFileSync(manifest.fsPath, bni)
        }},
        {name: 'mcp-json', run: async () => {
            log('Write .mcp.json for AI Agents: the project\'s .mcp.json names wc3 where no update moves it (~/.wc3/bin), the program is there, and it answers as the MCP server')
            const dir = path.join(out, 'mcp-project')
            fs.rmSync(dir, {recursive: true, force: true})
            fs.mkdirSync(dir, {recursive: true})
            fs.writeFileSync(path.join(dir, 'wc3.bni'), '')
            const said = await vscode.commands.executeCommand('wc3.project.mcp', dir)
            check(said?.[dir] === 'made', `written: ${JSON.stringify(said)}`)
            const doc = JSON.parse(fs.readFileSync(path.join(dir, '.mcp.json'), 'utf8'))
            const server = doc.mcpServers?.wc3
            check(server?.command === '${HOME}/.wc3/bin/wc3' && JSON.stringify(server.args) === '["mcp"]', `it names ${JSON.stringify(server)}`)
            const program = server.command.replace('${HOME}', os.homedir())
            check(fs.existsSync(program) && (fs.statSync(program).mode & 0o111) !== 0, `${program} is there, runnable`)
            check(fs.readFileSync(program).equals(fs.readFileSync(binary())), 'the extension\'s own wc3')
            // As an agent starts it: in the project, by the path the file gives.
            const {spawn} = require('child_process')
            const child = spawn(program, server.args, {cwd: dir})
            let got = ''
            child.stdout.on('data', d => { got += d })
            child.stdin.write(JSON.stringify({jsonrpc: '2.0', id: 1, method: 'initialize', params: {protocolVersion: '2024-11-05', capabilities: {}, clientInfo: {name: 'e2e', version: '0'}}}) + '\n')
            child.stdin.write(JSON.stringify({jsonrpc: '2.0', id: 2, method: 'tools/list'}) + '\n')
            await until(() => got.split('\n').filter(Boolean).length >= 2, 'the server answered twice')
            child.stdin.end()
            const [init, list] = got.split('\n').filter(Boolean).map(l => JSON.parse(l))
            const ext = vscode.extensions.all.find(e => e.packageJSON.name === 'wc3' && e.packageJSON.publisher === 'WarRaft')
            log(`    serverInfo: ${JSON.stringify(init.result.serverInfo)}`)
            check(init.result.serverInfo.version.startsWith(ext.packageJSON.version), `the extension's version (${ext.packageJSON.version})`)
            const names = list.result.tools.map(t => t.name)
            check(['code_check', 'jass_rename', 'mpq_read', 'tool_help'].every(n => names.includes(n)), `${names.length} tools, code_check and tool_help among them`)
            const read = list.result.tools.find(t => t.name === 'mpq_read')
            check('path' in read.inputSchema.properties && !('archive' in read.inputSchema.properties), 'mpq_read takes path (parameters named alike)')
        }},
        {name: 'keys', editor: true, run: async () => {
            log('The keys changed in the controls\' window: kept in the settings for every map, another\'s asked about, said in the tooltips; VS Code\'s own on them left alone')
            const setting = () => vscode.workspace.getConfiguration('wc3').inspect('editor.keys').globalValue ?? {}
            const page = m => we.panel.webview.postMessage(m)
            let list = null
            const hear = () => we.panel.webview.onDidReceiveMessage(m => { if (m.type === 'keyList') list = m.keyList })
            hear()
            const seen = async (more = {}) => {
                list = null
                page({type: 'keyList', ...more})
                return await until(() => list, 'the keys\' list')
            }
            const press = async (code, held = {}) => {
                page({type: 'key', key: code, code, ms: 1, ...held})
                await sleep(400)
            }
            const click = async on => {
                page({type: 'mouse', events: [['click', 0, 0]], on})
                await sleep(300)
            }
            const row = id => `.key-row[data-action="${id}"]`
            let l = await seen({open: true})
            check(l.rows.grid.join() === 'G' && l.rows['tool.items'].length === 0 && l.tips['tool.doodads'] === 'D', `${Object.keys(l.rows).length} actions; Grid: G`)
            await shot('keys')
            // The grid to H: nobody's.
            await click(`${row('grid')} .key-cap`)
            await press('KeyH')
            await until(() => setting().grid?.join() === 'H', `the setting: ${JSON.stringify(setting())}`)
            // Items to D: the doodads', asked; taken.
            await click(`${row('tool.items')} .key-add`)
            await press('KeyD')
            l = await seen()
            check(/^D is “Doodads”/.test(l.taken) && !setting()['tool.items'], `asked: ${l.taken}`)
            await shot('keys-taken')
            await click('.key-taken button')
            await until(() => setting()['tool.items']?.join() === 'D' && setting()['tool.doodads']?.length === 0, `taken: ${JSON.stringify(setting())}`)
            l = await seen()
            check(l.tips['tool.items'] === 'D' && l.tips['tool.doodads'] === '', 'the tooltips say it')
            // A key VS Code has (the side bar's): the page's alone.
            await click(`${row('window.map')} .key-add`)
            await press('KeyB', {ctrl: true})
            await until(() => setting()['window.map']?.join() === 'Ctrl+B', 'Map: Ctrl+B')
            await shot('keys-changed')
            await seen({open: false})
            await press('KeyD')
            await until(() => we.tool === 'place' && we.toolAt?.kind === 3, 'D: items')
            await press('KeyG')
            check(!(await seen()).grid, 'G: nothing now')
            await press('KeyH')
            check((await seen()).grid, 'H: the grid')
            await press('KeyH')
            await press('KeyB', {ctrl: true})
            await shot('ctrl-b')
            await press('KeyB', {ctrl: true})
            // The same press by the page and by VS Code's command: once.
            const drawn = () => { page({type: 'drawnKinds'}); return we.drawnKinds?.units }
            const units = drawn()
            await press('KeyU', {ctrl: true})
            await until(() => drawn() === !units, 'Ctrl+U once')
            await sleep(700)
            check(drawn() === !units, 'and no more')
            await vscode.commands.executeCommand('wc3.editor.key', {key: 'Ctrl+U'})
            await until(() => drawn() === units, 'Ctrl+U by the command')
            // Kept: the editor closed and opened again.
            await close()
            await open()
            hear()
            l = await seen({open: true})
            check(l.rows.grid.join() === 'H' && l.rows['tool.items'].join() === 'D', 'kept, the editor opened again')
            await click(`${row('grid')} .key-back`)
            await until(() => !setting().grid, 'the grid\'s back')
            await click('.key-all')
            await click('.key-all')
            await until(() => !Object.keys(setting()).length, 'all as they were')
            check((await seen()).rows.grid.join() === 'G', 'Grid: G')
            await seen({open: false})
        }},
        {name: 'select-ground', editor: true, run: async () => {
            log('The Select tool: its panel a filter, the settings in the window; a block of the ground picked by a drag, stamped, turned')
            const page = m => we.panel.webview.postMessage(m)
            const mouse = events => page({type: 'mouse', events})
            page({type: 'look', x: 48, y: 48, distance: 26, horizontal: 0, vertical: -1})
            page({type: 'tool', tool: 'select'})
            page({type: 'show', show: {selection: true}})
            page({type: 'pickKinds', kinds: 31})
            page({type: 'mouse', events: [['click', 0, 0]], on: '#tools-open'})
            await sleep(1200)
            mouse([['mousedown', -0.45, 0.1], ['mousemove', -0.3, -0.1]])
            await sleep(200)
            mouse([['mousemove', -0.1, -0.4]])
            await sleep(200)
            mouse([['mouseup', -0.1, -0.4], ['click', -0.1, -0.4]])
            const area = await until(() => we.area, 'the ground under the drag picked')
            const [w, h] = [area[2] - area[0], area[3] - area[1]]
            check(w > 1 && h > 1, `cells ${area}`)
            await sleep(700)
            check(we.thingPopup?.ground?.parts === 31, `the window has the ground: ${we.thingPopup?.title}, ${we.thingPopup?.about}`)
            await shot('ground-picked')
            page({type: 'stamp', action: 'hold'})
            await until(() => we.stamp?.ground, 'held as the stamp')
            page({type: 'stamp', action: 'turn', angle: 0.2})
            await until(() => Math.abs(we.stamp.turn - Math.PI / 2) < 1e-6, 'turned by a quarter')
            page({type: 'stamp', action: 'at', x: 0.4, y: 0})
            await shot('ground-stamp')
            we.pasted = undefined
            page({type: 'show', show: {collisions: false}})
            page({type: 'stamp', action: 'at', x: 0.4, y: 0, put: true})
            await until(() => we.pasted, `put: ${we.state?.message}`)
            page({type: 'stamp', action: 'drop'})
            page({type: 'show', show: {collisions: true}})
            await shot('ground-put')
            await vscode.commands.executeCommand('wc3.editor.key', {key: 'Ctrl+Z'})
            // A hero: its settings in the window, none in the panel.
            page({type: 'pickKinds', kinds: 15})
            check(await until(() => we.area === null, 'Terrain off: the ground let go') || true, 'Terrain off: the ground let go')
            page({type: 'look', world: true, x: 0, y: 0, distance: 10, horizontal: 0, vertical: -0.8})
            await sleep(700)
            page({type: 'place', kind: 2, id: 'Hamg', x: 0, y: -0.2})
            await sleep(900)
            page({type: 'click', x: 0, y: -0.15})
            const hero = await until(() => we.thingPopup?.object === 'Hamg' && we.thingPopup, 'the hero picked')
            check(hero.settings.player !== undefined && hero.settings.hp === '' && hero.lists.includes('Inventory'), `its settings: ${JSON.stringify(hero.settings)}, ${hero.lists}`)
            await shot('hero')
            page({type: 'thingField', field: 'hp', value: 50})
            await until(() => we.thing && new Map(we.thing.fields).get('hp') === 50, 'its hit points set')
            page({type: 'thingField', field: 'hp', value: ''})
            await until(() => new Map(we.thing.fields).get('hp') === -1, 'emptied: its type\'s')
            page({type: 'pickKinds', kinds: 11})
            await until(() => we.thing === null, 'Units off: it\'s let go')
            page({type: 'pickKinds', kinds: 15})
            page({type: 'box', x0: -0.9, y0: -0.9, x1: 0.9, y1: 0.9})
            await sleep(900)
            await shot('several')
            page({type: 'show', show: {typed: 'set'}})
            await shot('several-set')
            page({type: 'show', show: {typed: 'add', selection: false}})
            await shot('panel-alone')
        }},
        {name: 'lift-and-grid', editor: true, run: async () => {
            log('A doodad raised by the arrow over its frame, by the keys; dragged with Shift: by the grid')
            const page = m => we.panel.webview.postMessage(m)
            let thing = null
            let frame = null
            we.panel.webview.onDidReceiveMessage(m => {
                if (m.type === 'thing') thing = m.thing
                if (m.type === 'handles') frame = m
            })
            const field = k => new Map(thing?.fields ?? []).get(k)
            const handles = async () => {
                await sleep(400)
                frame = null
                page({type: 'handles'})
                return await until(() => frame, 'the frame')
            }
            const drag = async (from, to, more = {}, between = async () => {}) => {
                const mouse = events => page({type: 'mouse', events, ...more})
                mouse([['mousemove', ...from]])
                await sleep(100)
                mouse([['mousedown', ...from], ['mousemove', (from[0] + to[0]) / 2, (from[1] + to[1]) / 2]])
                await sleep(300)
                mouse([['mousemove', ...to]])
                await sleep(400)
                await between()
                mouse([['mouseup', ...to], ['click', ...to]])
                await sleep(500)
            }
            page({type: 'look', world: true, x: 0, y: 0, distance: 10, horizontal: 0, vertical: -0.8})
            page({type: 'place', kind: 0, id: 'CPms', x: 0, y: 0})
            await sleep(700)
            page({type: 'tool', tool: 'select'})
            page({type: 'show', show: {selection: true}})
            page({type: 'click', x: 0, y: 0.03})
            await until(() => field('scale_x') === 1, 'a doodad picked')
            const was = {x: field('x'), y: field('y'), z: field('z')}
            let f = await handles()
            check(f.handles.places.lift && f.handles.places['z+'] && f.handles.places.lift[1] > f.handles.places['z+'][1], 'the arrow over the top')
            page({type: 'mouse', buttons: 0, events: [['mousemove', ...f.handles.places.lift]]})
            f = await handles()
            check(/Height \(Z\)/.test(f.said), `the mouse over it: "${f.said}"`)
            await shot('lift')
            const at = f.handles.places.lift
            let said = ''
            await drag(at, [at[0], at[1] + 0.2], {}, async () => {
                said = (await handles()).said
                await shot('lifted')
            })
            check(field('z') > was.z + 10 && field('x') === was.x && field('scale_z') === 1, `raised ("${said}"): z ${was.z} to ${field('z')}`)
            check(said.includes(`Z ${Math.round(field('z'))} `), 'the height said is the thing\'s')
            page({type: 'button', id: 'undo'})
            await until(() => Math.abs(field('z') - was.z) < 0.01, 'one undo')
            await drag(at, [at[0], at[1] + 0.2], {shift: true})
            check(Math.abs((field('z') - was.z) / 16 - Math.round((field('z') - was.z) / 16)) < 0.01 && field('z') > was.z, `with Shift by 16: +${field('z') - was.z}`)
            page({type: 'button', id: 'undo'})
            await until(() => Math.abs(field('z') - was.z) < 0.01, 'undone')
            page({type: 'key', key: 'PageUp', code: 'PageUp', ms: 1, shift: true})
            await until(() => Math.abs(field('z') - was.z - 16) < 0.01, `Shift+Page Up: ${field('z')}`)
            page({type: 'key', key: 'PageDown', code: 'PageDown', ms: 1, shift: true})
            await until(() => Math.abs(field('z') - was.z) < 0.01, `Shift+Page Down: ${field('z')}`)
            // Dragged by the grid, from the thing itself with Shift held.
            await drag([0, 0.03], [0.13, 0.17], {shift: true})
            check(field('x') !== was.x && field('x') % 64 === 0 && field('y') % 64 === 0, `with Shift on the grid: ${was.x}, ${was.y} to ${field('x')}, ${field('y')}`)
            await shot('on-grid')
            for (let i = 0; i < 4; i++) page({type: 'button', id: 'undo'})
            await sleep(500)
        }},
        {name: 'custom-only', editor: true, run: async () => {
            log("Custom only wherever a list mixes the map's own with the game's")
            const page = m => we.panel.webview.postMessage(m)
            const click = async (on, ms = 600) => {
                page({type: 'mouse', events: [['click', 0, 0]], on})
                await sleep(ms)
            }
            page({type: 'key', key: 'KeyD', code: 'KeyD', ms: 1})
            await sleep(1000)
            await shot('palette-all')
            await click('#object-only input')
            await shot('palette-custom')
            await click('#object-only input')
            page({type: 'object', action: 'open'})
            page({type: 'object', action: 'kind', k: 3})
            await sleep(1000)
            await click('.obj-states [data-token="state:2"] input')
            await shot('objects-custom')
            check(we.objects.only.includes('state:2'), 'Custom only on')
            page({type: 'object', action: 'kind', k: 0})
            await sleep(1000)
            await click('.obj-states [data-token="state:1"] input')
            await shot('objects-custom-changed')
            page({type: 'object', action: 'pick', id: we.objects.rows?.[0]?.id ?? 'hfoo'})
            await sleep(1000)
            await click('.obj-pick[data-tip="Pick from the list"]', 1000)
            await click('.obj-picker .kit-only input')
            await shot('picker-custom')
            page({type: 'object', action: 'close'})
            // A parameter that's an ability (Castle's Init Skills).
            await click('#triggers-open', 2500)
            page({type: 'openTrigger', nth: 7})
            await sleep(1500)
            await click('#trg-root .row .link[data-path="1"]', 1500)
            await click('#trg-root .kit-only input, .dialog .kit-only input')
            await shot('trigger-custom')
            page({type: 'key', key: 'Escape', code: 'Escape', ms: 1})
            await click('#triggers-open')
            await click('#constants-open', 1000)
            await click('#constants-panel .kit-only input')
            await shot('constants-changed')
            await click('#constants-open')
            page({type: 'key', key: 'KeyU', code: 'KeyU', ms: 1})
            await click('#tools-strip [data-tool="sounds"], [data-tool="sounds"]')
            await click('#sound-browse', 4000)
            await click('#sound-only input')
            await shot('sounds-custom')
        }},
        {name: 'transitions', run: async () => {
            log('Screen Transitions: every shader made by WebGL, one set, its script put into a text')
            const doc = await vscode.workspace.openTextDocument({language: 'jass', content: 'function F takes nothing returns nothing\n    \nendfunction\n'})
            const editor = await vscode.window.showTextDocument(doc)
            editor.selection = new vscode.Selection(1, 4, 1, 4)
            const page = await vscode.commands.executeCommand('wc3.transitions.open')
            await until(() => page.state?.code, 'the page set and its script')
            await sleep(1500)
            const say = m => {
                page.state = undefined
                page.panel.webview.postMessage({type: 'test', ...m})
            }
            say({compile: true})
            const {wrong} = await until(() => page.state?.wrong && page.state, 'all compiled', 120000)
            check(!wrong.length, `every shader made${wrong.length ? `, not: ${wrong.slice(0, 5).join('; ')}` : ''}`)
            say({name: 'CircleIris', set: {center: [0.3, 0.7], backColor: [200, 0, 0, 255]}, progress: 0.35})
            await until(() => page.state?.code?.includes('"center", 0.3, 0.7'), 'the script of the values')
            check(page.state.drawn > 10, `the cards seen are drawn (${page.state.drawn})`)
            check(page.state.code.includes('"backColor", 200, 0, 0, 255'), 'the colour in it')
            await shot('transitions')
            say({name: 'LumaWipe', set: {luma: 'ReplaceableTextures\\Selection\\SpellAreaOfEffect.blp'}, progress: 0.5, search: 'wipe'})
            await until(() => page.state?.code?.includes('SpellAreaOfEffect'), 'the texture in the script')
            await sleep(3000)
            await shot('transitions-texture')
            say({click: 'insert'})
            await until(() => doc.getText().includes('\n    call ScreenTransitionStart()\nendfunction'), 'the script in the text, indented')
            check(true, 'the script put where the cursor was')
            await vscode.commands.executeCommand('workbench.action.revertAndCloseActiveEditor')
            page.panel.dispose()
        }},
        {name: 'agent-tools', run: async () => {
            log('What an agent does, by commands: a project keeping its map, code out of triggers, a scenario, the script without the game')
            const root = vscode.workspace.workspaceFolders[0].uri.fsPath
            const game = /game=(.*)/.exec(fs.readFileSync(path.join(root, 'wc3.bni'), 'utf8'))[1].replace(/^"|"$/g, '')
            // A project of a map kept as it is (the workspace's map, in a folder of its own).
            const own = path.join(root, 'kept')
            fs.mkdirSync(own)
            const map = path.join(own, 'Hero Map.w3x')
            fs.copyFileSync(path.join(root, 'map.w3x'), map)
            await vscode.commands.executeCommand('wc3.project.fromMap', vscode.Uri.file(map), {game, keep: true})
            const bni = () => fs.readFileSync(path.join(own, 'wc3.bni'), 'utf8')
            check(fs.existsSync(map) && !fs.existsSync(path.join(own, 'root')) && /^root="Hero Map\.w3x"$/m.test(bni()) && /^sources=src$/m.test(bni()), 'the map kept under its name, the code in src')
            const took = await vscode.commands.executeCommand('wc3.wct.takeOut', vscode.Uri.file(map), {})
            check(took?.files.length > 0 && took.files.every(f => fs.existsSync(path.join(own, 'src', f))), `code out of its triggers: ${took?.files.join(', ')}`)
            check(fs.existsSync(took.backup), 'the map as it was kept')
            // The root's old script: nothing said of it; the code's checked.
            const code = vscode.Uri.file(path.join(own, 'src', took.files.at(-1)))
            await vscode.window.showTextDocument(code)
            await until(() => vscode.languages.getDiagnostics(code).length, 'the code checked', 60000)
            const old = vscode.languages.getDiagnostics().filter(([u, d]) => u.path.includes('/kept/') && u.path.endsWith('/war3map.j') && d.length)
            check(!old.length, 'nothing said of the war3map.j a build makes anew')
            // A scenario: the example elsewhere, its pictures of a file's.
            await vscode.commands.executeCommand('workbench.action.closeAllEditors')
            await vscode.commands.executeCommand('wc3.game.play')
            check(vscode.window.activeTextEditor?.document.languageId === 'wc3-scenario', 'a new scenario with an example')
            await sleep(1000)
            await shot('scenario')
            await vscode.commands.executeCommand('workbench.action.revertAndCloseActiveEditor')
            const file = path.join(own, 'look.scenario')
            fs.writeFileSync(file, '// The start.\n2s shot start\n2500ms click 0.5 0.45\n3s shot\n')
            const played = await vscode.commands.executeCommand('wc3.game.play', vscode.Uri.file(file))
            check(played?.shots.length === 2 && played.shots.every(s => fs.existsSync(s.file)), 'two pictures of the game')
            await sleep(3000)
            await shot('scenario-result')
            const state = await vscode.commands.executeCommand('wc3.jass.state', vscode.Uri.file(path.join(own, 'wc3.bni')), {seconds: 1})
            check(state?.objects?.total > 0 && vscode.window.activeTextEditor?.document.languageId === 'json', `the script's state: ${state?.objects?.total} objects`)
            await vscode.commands.executeCommand('workbench.action.revertAndCloseActiveEditor')
        }},
        {name: 'stands', editor: true, run: async () => {
            log('Units by their required animations: the towers of one HumanTower each its own (a map with them round its middle)')
            we.panel.webview.postMessage({type: 'look', x: 64, y: 47, distance: 16, vertical: -0.9, horizontal: 0})
            await sleep(3000)
            await shot('stands')
        }},
        {name: 'strokes', editor: true, run: async () => {
            log('A quick crooked stroke and quick clicks: the whole way laid, shown soon after')
            const page = m => we.panel.webview.postMessage(m)
            page({type: 'look', x: 48, y: 48, distance: 30, vertical: -1.57, horizontal: 0})
            await sleep(1500)
            page({type: 'key', key: 'KeyT', code: 'KeyT', ms: 1})
            await until(() => we.toolAt?.terrainWindow && we.toolAt.palette, 'the terrain window')
            for (const on of ['#terrain-panel [data-tool="texture"]', '#textures > :last-child', '#terrain-sizes [data-size="2"]']) {
                page({type: 'mouse', events: [['click', 0, 0]], on})
                await sleep(300)
            }
            // A zigzag, no pause between its points; then clicks in a row.
            const way = Array.from({length: 13}, (_, i) => [-0.6 + i * 0.08, i % 2 ? 0.5 : 0])
            page({type: 'mouse', events: [['mousedown', ...way[0]], ...way.map(p => ['mousemove', ...p]), ['mouseup', ...way.at(-1)]]})
            for (let i = 0; i < 12; i++) {
                const at = [-0.6 + i * 0.08, -0.4]
                page({type: 'mouse', events: [['mousedown', ...at], ['mouseup', ...at]]})
            }
            await sleep(1500)
            await shot('strokes')
            // The ground raised and a cliff cut, shown by pieces: the same picture as all of it told again.
            for (const [tool, y] of [['raise', 0.25], ['cliffUp', -0.1], ['cliffDown', -0.7]]) {
                page({type: 'mouse', events: [['click', 0, 0]], on: `#terrain-panel [data-tool="${tool}"]`})
                await until(() => we.tool === tool, tool)
                page({type: 'mouse', events: [['mousedown', -0.5, y], ['mousemove', 0, y], ['mousemove', 0.3, y], ['mouseup', 0.3, y]]})
                await sleep(500)
            }
            await sleep(800)
            const cliffs = JSON.stringify(we.cliffs)
            await shot('pieces')
            we.cliffs = undefined
            page({type: 'button', id: 'undo'})
            await until(() => we.cliffs, 'undone')
            await sleep(500)
            we.cliffs = undefined
            page({type: 'button', id: 'redo'})
            await until(() => we.cliffs, 'done again: all of it told')
            await sleep(1000)
            await shot('whole')
            check(JSON.stringify(we.cliffs) === cliffs, `as many cliffs: ${cliffs} ${JSON.stringify(we.cliffs)}`)
        }},
        {name: 'variations', run: async () => {
            log("A doodad's model named without its variation: asked which, opened")
            const root = vscode.workspace.workspaceFolders[0].uri.fsPath
            const opened = vscode.commands.executeCommand('wc3.storage.openFile', {root, name: 'Doodads\\Ruins\\Plants\\Ruins_Flower\\Ruins_Flower.mdx'})
            await sleep(4000)
            await shot('which')
            await vscode.commands.executeCommand('workbench.action.quickOpenSelectNext')
            await vscode.commands.executeCommand('workbench.action.acceptSelectedQuickOpenItem')
            await opened
            await until(() => vscode.window.tabGroups.activeTabGroup.activeTab?.label === 'Ruins_Flower1.mdx', 'the second opened')
            await sleep(2500)
            await shot('flower')
        }},
        {name: 'own-model', run: async () => {
            log("A model of the map's root, by its path in the game: the root's file itself opened, its textures as from the Explorer")
            if (!process.env.E2E_MODEL || !process.env.E2E_TEXTURE) return log('  not run: E2E_MODEL (the game\'s VillagerMan.mdx) and E2E_TEXTURE (its gutz.blp) say what to copy')
            const own = path.join(vscode.workspace.workspaceFolders[0].uri.fsPath, 'own')
            const dir = path.join(own, 'root', 'Models')
            fs.mkdirSync(dir, {recursive: true})
            const game = /game=.*/.exec(fs.readFileSync(path.join(own, '..', 'wc3.bni'), 'utf8'))[0]
            fs.writeFileSync(path.join(own, 'wc3.bni'), `[project]\n${game}\n\n[map]\nroot=root\n`)
            fs.copyFileSync(process.env.E2E_MODEL, path.join(dir, 'Mercenary.mdx'))
            await vscode.commands.executeCommand('wc3.storage.openFile', {root: own, name: 'Models\\Mercenary.mdx'})
            const tab = await until(() => vscode.window.tabGroups.activeTabGroup.activeTab, 'opened')
            check(tab.input.uri.fsPath === path.join(dir, 'Mercenary.mdx'), `the root's file: ${tab.input.uri}`)
            await sleep(3000)
            await shot('own-model')
            // Its textures opened: the root's own as its file, the game's read-only.
            const {modelViews} = api
            fs.mkdirSync(path.join(own, 'root', 'Textures'))
            fs.copyFileSync(process.env.E2E_TEXTURE, path.join(own, 'root', 'Textures', 'Gutz.BLP'))
            const view = await until(() => modelViews.get(tab.input.uri.toString()), 'the view')
            for (const [t, scheme, name] of [[1, 'file', path.join('root', 'Textures', 'Gutz.BLP')], [0, 'wc3game', path.join('VillagerMan', 'VillagerMale.blp')]]) {
                view.panel.reveal()
                await sleep(700)
                view.panel.webview.postMessage({type: 'test', textures: true, openTexture: t})
                const at = await until(() => {
                    const u = vscode.window.tabGroups.activeTabGroup.activeTab?.input?.uri
                    return u?.path.toLowerCase().endsWith('.blp') && u.scheme === scheme && u
                }, `texture ${t} opened`)
                check(at.path.endsWith(name), `texture ${t}: ${at.scheme} ${name}`)
            }
        }},
        {name: 'game-log', run: async () => {
            log('The game ended failing: its terminal stays, its log to copy; ended well or stopped, it closes')
            const {startGame} = require('../debug')
            const sh = (script, env) => startGame({program: '/bin/sh', args: ['-c', script], cwd: path.dirname(map)}, env)
            const terms = () => vscode.window.terminals.filter(t => t.name.includes('Warcraft III'))
            const bad = await sh('echo "panicked at $WHERE $RUST_BACKTRACE"; sleep 1; exit 101', {WHERE: 'here'})
            check(await bad.ended === 101, 'its code')
            await sleep(1500)
            check(terms().length === 1, 'the terminal is there after it')
            await shot('game-log')
            terms()[0].show()
            await vscode.env.clipboard.writeText('')
            for (const c of ['selectAll', 'copySelection', 'clearSelection']) await vscode.commands.executeCommand(`workbench.action.terminal.${c}`)
            const text = await vscode.env.clipboard.readText()
            check(text.includes('panicked at here 1'), `its log copied: ${JSON.stringify(text)}`)
            const two = [await sh('sleep 2'), await sh('sleep 60')]
            check(await two[0].ended === 0, 'the next ended well, another playing beside it')
            await until(() => terms().length === 1, 'the failed one closed as the next started, the one that ended well too')
            two[1].stop()
            await two[1].ended
            await until(() => !terms().length, 'the stopped one closed')
            const closed = await sh('sleep 60')
            await until(() => terms().length === 1, 'started')
            await sleep(500)
            terms()[0].dispose()
            check(await closed.ended === undefined, 'its terminal closed: ended, nothing said')
        }},
        {name: 'shadows', editor: true, run: async () => {
            log('A hill raised and saved: the shadows made again into .generated, shown at once')
            const page = m => we.panel.webview.postMessage(m)
            const file = path.join(vscode.workspace.workspaceFolders[0].uri.fsPath, '.generated', 'war3map.shd')
            const save = async () => {
                fs.rmSync(file, {force: true})
                we.light = undefined
                page({type: 'button', id: 'save'})
                await until(() => fs.existsSync(file) && we.light, 'the shadows made and told')
                await sleep(500)
                return fs.readFileSync(file)
            }
            const dark = b => b.reduce((n, c) => n + (c ? 1 : 0), 0)
            page({type: 'look', x: 48, y: 48, distance: 30, vertical: -0.9, horizontal: 0})
            page({type: 'show', show: {pathing: false, minimap: false, shadows: true}})
            page({type: 'key', key: 'KeyT', code: 'KeyT', ms: 1})
            await until(() => we.toolAt?.terrainWindow && we.toolAt.palette, 'the terrain window')
            const hill = async () => {
                page({type: 'mouse', events: [['click', 0, 0]], on: '#terrain-panel [data-tool="raise"]'})
                await until(() => we.tool === 'raise', 'raise')
                for (let i = 0; i < 25; i++) page({type: 'mouse', events: [['mousedown', 0, 0], ['mouseup', 0, 0]]})
                await sleep(1500)
            }
            await hill()
            const once = await save()
            await hill()
            const twice = await save()
            await shot('shadows')
            check(once.length === twice.length && !once.equals(twice), `cells in shadow: ${dark(once)}, higher ${dark(twice)}`)
            // The map itself, an archive written over by the first save, saved again.
            check(!we.state?.dirty, 'saved twice: nothing left unsaved, nothing asked')
        }},
        {name: 'ramps', editor: true, run: async () => {
            log('Ramps that meet at a corner, straight and crooked, and their sides (pictures; on Korea: its middle)')
            const look = async (x, y, name) => {
                we.panel.webview.postMessage({type: 'look', x, y, distance: 14, vertical: -0.95, horizontal: 0})
                await sleep(1800)
                await shot(name)
            }
            await look(82, 60, 'ramps-a')
            await look(29, 28, 'ramps-b')
            await look(45, 32, 'ramps-c')
        }},
        {name: 'texture-again', editor: true, run: async () => {
            log('A texture at random over the same texture: as it was with the switch off, anew with it on; the switches of the panels (pictures)')
            const page = m => we.panel.webview.postMessage(m)
            const click = async on => {
                page({type: 'mouse', events: [['click', 0, 0]], on})
                await sleep(400)
            }
            const lay = async () => {
                page({type: 'mouse', events: [['mousedown', 0, 0], ['mouseup', 0, 0]]})
                await sleep(1500)
                page({type: 'mouse', buttons: 0, events: [['mousemove', 0.98, -0.98]]})
                await sleep(300)
            }
            page({type: 'look', x: 48, y: 48, distance: 14, vertical: -1.57, horizontal: 0})
            await sleep(1000)
            page({type: 'key', key: 'KeyT', code: 'KeyT', ms: 1})
            await until(() => we.toolAt?.terrainWindow && we.toolAt.palette, 'the terrain window')
            await click('#terrain-panel [data-tool="texture"]')
            await click('#textures > :last-child')
            await click('#terrain-sizes [data-size="8"]')
            await click('#texture-variations [data-variation="9"]')
            await lay()
            await shot('again-one-variation')
            await click('#texture-variations [data-variation="-1"]')
            await lay()
            await shot('again-off')
            await click('#texture-again')
            await lay()
            await shot('again-on')
            await click('#texture-again')
            for (let i = 0; i < 3; i++) page({type: 'button', id: 'undo'})
            page({type: 'object', action: 'open'})
            page({type: 'object', action: 'kind', k: 0})
            await sleep(800)
            page({type: 'object', action: 'pick', id: 'hfoo'})
            await sleep(800)
            await shot('switches-objects')
            page({type: 'object', action: 'close'})
            page({type: 'mapInfo', action: 'open'})
            await sleep(800)
            await shot('switches-info')
            await click('#triggers-open')
            await sleep(1000)
            await shot('switches-triggers')
            await click('#triggers-open')
        }},
        {name: 'objects-fold', editor: true, run: async () => {
            log("The object editor's categories closed and opened by their heads, kept as the map is closed and opened again")
            let objects = null
            const start = async () => {
                objects = null
                we.panel.webview.onDidReceiveMessage(m => { if (m.type === 'objects') objects = m.objects })
                page({type: 'object', action: 'open'})
                page({type: 'object', action: 'kind', k: 0})
                await until(() => objects?.kind === 0 && objects.groups.length > 3, 'the units listed')
            }
            const page = m => we.panel.webview.postMessage(m)
            const click = on => page({type: 'mouse', events: [['click', 0, 0]], on})
            await start()
            const [first, second] = objects.groups
            check(objects.closed.length === 0, 'all open at first')
            await shot('groups-open')
            click('#objects-panel .obj-group')
            await until(() => objects.closed.length === 1, `${first} closed`)
            check(objects.closed[0] === first && objects.groups[1] === second, `${first} closed, ${second} under it`)
            await shot('group-closed')
            await close()
            await open()
            await start()
            check(objects.closed.length === 1 && objects.closed[0] === first, `${first} closed still, the editor opened again`)
            click('#objects-panel .obj-group')
            await until(() => objects.closed.length === 0, 'opened by a click')
            click('#objects-panel button[aria-label="Close All"]')
            await until(() => objects.closed.length === objects.groups.length, 'all closed by the button')
            await shot('groups-all-closed')
            page({type: 'object', action: 'pick', id: 'hfoo'})
            await until(() => objects.picked?.id === 'hfoo' && objects.closed.length === objects.groups.length - 1, "one gone to: its category opened, the others' not")
            await shot('group-of-picked-opened')
            click('#objects-panel button[aria-label="Close All"]')
            await until(() => objects.closed.length === objects.groups.length, 'all closed again')
            click('#objects-panel button[aria-label="Open All"]')
            await until(() => objects.closed.length === 0, 'all opened')
            page({type: 'object', action: 'close'})
        }},
        {name: 'hidden-and-tilt', editor: true, run: async () => {
            log('The palette counts the types World Editor hides (Placeable In Editor off) and shows them when asked; the object editor takes a tilt below 0 (the game\'s fixed turn)')
            const page = m => we.panel.webview.postMessage(m)
            let palette = null
            let objects = null
            const heard = we.panel.webview.onDidReceiveMessage(m => {
                if (m.type === 'palette') palette = m
                if (m.type === 'objects') objects = m.objects
            })
            page({type: 'tool', tool: 'place'})
            page({type: 'mouse', events: [['click', 0, 0]], on: '#tool-strip [data-tool="place"][data-kind="2"]'})
            await sleep(500)
            const search = async text => {
                palette = null
                page({type: 'palette', search: text})
                return await until(() => palette, `the palette searched for ${text}`)
            }
            let p = await search('uloc')
            if (/^Hide/.test(p.more)) {
                page({type: 'mouse', events: [['click', 0, 0]], on: '#object-hidden'})
                p = await search('uloc')
            }
            check(p.rows.length === 0 && /^Show 1 not placeable/.test(p.more), `Locust hidden, counted: ${JSON.stringify(p)}`)
            await shot('palette-hidden-counted')
            page({type: 'mouse', events: [['click', 0, 0]], on: '#object-hidden'})
            p = await search('uloc')
            check(p.rows.some(r => r.key === '2:uloc' && r.hidden) && /^Hide 1/.test(p.more), `shown when asked, marked: ${JSON.stringify(p)}`)
            await shot('palette-hidden-shown')
            page({type: 'mouse', events: [['click', 0, 0]], on: '#object-hidden'})
            await search('')
            page({type: 'object', action: 'open'})
            page({type: 'object', action: 'kind', k: 3})
            await sleep(800)
            page({type: 'object', action: 'pick', id: 'ARrk'})
            await until(() => objects?.picked?.id === 'ARrk', 'a doodad picked')
            const roll = () => objects.picked.fields.find(([f]) => f === 'dmar')
            page({type: 'object', action: 'field', field: 'dmar', level: 0, value: '-1.57'})
            await until(() => roll()?.[2] === '-1.57', `Max Roll -1.57 taken: ${JSON.stringify(roll())}`)
            check(roll()[3], 'Max Roll changed to -1.57')
            await shot('tilt-below-0')
            page({type: 'button', id: 'undo'})
            await until(() => roll()?.[3] === false, 'one undo')
            page({type: 'object', action: 'close'})
            heard.dispose()
        }},
        {name: 'handles', editor: true, run: async () => {
            log('The frame of handles over a doodad picked: a side pulled, the other stays; the top, a corner; its type\'s limit said; turned by the ring, a long one turned a quarter as long; the window\'s X dragged; a unit has the ring alone')
            const page = m => we.panel.webview.postMessage(m)
            let thing = null
            let frame = null
            const heard = we.panel.webview.onDidReceiveMessage(m => {
                if (m.type === 'thing') thing = m.thing
                if (m.type === 'handles') frame = m
            })
            const field = name => thing?.fields.find(([n]) => n === name)?.[1]
            const handles = async (what = 'the frame') => {
                await sleep(300)
                frame = null
                page({type: 'handles'})
                return await until(() => frame, what)
            }
            const mouse = (events, more = {}) => page({type: 'mouse', events, ...more})
            /** The handle at `from` pulled to `to` (`between`: before it's let go). */
            const pull = async (from, to, more = {}, between = async () => {}) => {
                mouse([['mousemove', ...from], ['mousedown', ...from], ['mousemove', (from[0] + to[0]) / 2, (from[1] + to[1]) / 2], ['mousemove', ...to]], more)
                await sleep(400)
                await between()
                mouse([['mouseup', ...to], ['click', ...to]], more)
                await sleep(500)
            }
            const close = (a, b, by = 0.6) => Math.abs(a - b) < by
            const shown = v => Math.round(v * 100) / 100
            page({type: 'look', world: true, x: 0, y: 0, distance: 8, horizontal: 0, vertical: -0.8})
            page({type: 'place', kind: 0, id: 'CPms', x: 0, y: 0})
            await sleep(700)
            page({type: 'tool', tool: 'select'})
            page({type: 'show', show: {selection: true}})
            page({type: 'click', x: 0, y: 0.03})
            await until(() => field('scale_x') === 1, 'a doodad picked')
            page({type: 'thingField', field: 'facing', value: 0})
            await until(() => field('facing') === 0, 'facing 0')
            const [low, high] = [thing.frame.low[0], thing.frame.high[0]]
            log(`its scale ${low} to ${high}`)
            let f = await handles()
            check(f.handles.places['x+'] && f.handles.places['z+'] && f.handles.places['corner++'] && f.handles.ring.length, `its handles: ${Object.keys(f.handles.places).join(' ')}, the ring`)
            await shot('frame')
            // The right side a little to the right: the left where it was.
            const left = () => field('x') + f.handles.lo[0] * 128
            const was = {x: field('x'), left: left(), y: field('y')}
            let at = f.handles.places['x+']
            let said = ''
            await pull(at, [at[0] + 0.012, at[1]], {}, async () => {
                said = (await handles()).said
                await shot('side-pulled')
            })
            f = await handles()
            check(field('scale_x') > 1 && field('scale_y') === 1 && close(left(), was.left) && field('y') === was.y, `the right side pulled ("${said}"): scale ${shown(field('scale_x'))}, the left side stays (${shown(was.left)}, ${shown(left())})`)
            check(thing.index === 0 || f.handles, 'it is still the one picked')
            // One undo.
            page({type: 'button', id: 'undo'})
            await until(() => field('scale_x') === 1 && close(field('x'), was.x, 0.01), 'one undo')
            // Far past its type's most: it stops there and says why.
            at = (await handles()).handles.places['x+']
            await pull(at, [at[0] + 0.4, at[1]], {}, async () => {
                said = (await handles()).said
                await shot('stopped')
            })
            check(close(field('scale_x'), high, 0.001) && /most its type allows/.test(said), `it stops at ${high}: "${said}"`)
            page({type: 'button', id: 'undo'})
            await until(() => field('scale_x') === 1, 'undone')
            // The top, then a corner (smaller), then both sides with Alt.
            at = (await handles()).handles.places['z+']
            await pull(at, [at[0], at[1] + 0.03])
            check(field('scale_z') > 1 && field('scale_x') === 1 && field('fixed_z') === 0, `the top: scale Z ${shown(field('scale_z'))}, still on the ground`)
            page({type: 'button', id: 'undo'})
            await until(() => field('scale_z') === 1, 'undone')
            f = await handles()
            at = f.handles.places['corner++']
            const [cx, cy] = f.handles.places['corner--']
            await pull(at, [at[0] + (cx - at[0]) * 0.12, at[1] + (cy - at[1]) * 0.12])
            check(field('scale_x') < 1 && field('scale_x') === field('scale_y') && close(field('scale_y'), field('scale_z'), 1e-4), `a corner: ${shown(field('scale_x'))} all three ways`)
            page({type: 'button', id: 'undo'})
            await until(() => field('scale_x') === 1, 'undone')
            at = (await handles()).handles.places['x+']
            await pull(at, [at[0] + 0.012, at[1]], {alt: true})
            check(field('scale_x') > 1, `with Alt both sides: ${shown(field('scale_x'))} (x ${shown(field('x'))}, was ${shown(was.x)}), not turned (${field('facing')})`)
            check(field('facing') === 0, 'a handle before the turn of Alt and a drag')
            // Turned a quarter by the ring, with Shift by 15 degrees: as long as it was, along the map's y.
            const long = field('scale_x')
            f = await handles()
            const ring = f.handles.ring
            mouse([['mousemove', ...ring[5]], ['mousedown', ...ring[5]], ...[8, 11, 14, 17, 21].map(i => ['mousemove', ...ring[i]])], {shift: true})
            await sleep(500)
            said = (await handles()).said
            await shot('ring')
            mouse([['mouseup', ...ring[21]], ['click', ...ring[21]]], {shift: true})
            await until(() => field('facing') === 90, `turned by the ring ("${said}")`)
            check(close(field('scale_y'), long, 0.001) && close(field('scale_x'), 1, 0.001), `as long as it was: scale ${shown(field('scale_x'))}, ${shown(field('scale_y'))}`)
            // Between quarters: skewed, as the game has it.
            page({type: 'thingField', field: 'facing', value: 45})
            await until(() => field('facing') === 45, 'facing 45')
            f = await handles()
            check(!f.handles.straight, 'it is not along the map')
            await shot('skewed')
            // The window's X dragged.
            const x = field('x')
            page({type: 'mouse', on: '.thing-popup-input span', events: [['mousedown', 0, 0]]})
            page({type: 'mouse', on: '.thing-popup-input span', events: [['mousemove', 8, 0], ['mouseup', 8, 0]]})
            await until(() => field('x') > x + 5, 'the window\'s X dragged')
            check(true, `the window's X dragged: ${shown(x)} to ${shown(field('x'))}`)
            await shot('window')
            // A unit: the ring alone.
            page({type: 'place', kind: 2, id: 'hfoo', x: 0.4, y: 0.2})
            await sleep(700)
            page({type: 'tool', tool: 'select'})
            page({type: 'click', x: 0.4, y: 0.23})
            await until(() => field('hp') !== undefined, 'a unit picked')
            f = await handles()
            check(f.handles && !Object.keys(f.handles.places).length && f.handles.ring.length, 'a unit: the ring alone')
            await shot('unit')
            for (let i = 0; i < 8; i++) page({type: 'button', id: 'undo'})
            await sleep(500)
            heard.dispose()
        }},
        {name: 'handles-several', editor: true, run: async () => {
            log('The frame round several things picked, and a group saved picked again: a side stretches them as one, the other side stays; a corner with a destructable among them; each in place; the ring; one undo each')
            const page = m => we.panel.webview.postMessage(m)
            let thing = null
            let frame = null
            const heard = we.panel.webview.onDidReceiveMessage(m => {
                if (m.type === 'thing') thing = m.thing
                if (m.type === 'handles') frame = m
            })
            const handles = async () => {
                await sleep(400)
                frame = null
                page({type: 'handles'})
                return await until(() => frame, 'the frame')
            }
            const mouse = (events, more = {}) => page({type: 'mouse', events, ...more})
            const pull = async (from, to, more = {}, between = async () => {}) => {
                mouse([['mousemove', ...from], ['mousedown', ...from], ['mousemove', (from[0] + to[0]) / 2, (from[1] + to[1]) / 2], ['mousemove', ...to]], more)
                await sleep(400)
                await between()
                mouse([['mouseup', ...to], ['click', ...to]], more)
                await sleep(400)
            }
            const undo = async () => {
                page({type: 'button', id: 'undo'})
                await sleep(400)
            }
            const shown = v => Math.round(v * 100) / 100
            const sides = f => ({left: f.handles.at[0] + f.handles.lo[0], right: f.handles.at[0] + f.handles.hi[0], low: f.handles.at[1] + f.handles.lo[1], high: f.handles.at[1] + f.handles.hi[1]})
            const near = (a, b, by = 0.02) => Math.abs(a - b) < by
            page({type: 'show', show: {selection: true, around: true}})
            // (Flat ground with nothing on it: 8 by 5 cells.)
            page({type: 'look', world: true, x: -4544, y: -7680, distance: 9, horizontal: 0, vertical: -0.8})
            const put = async (kind, id, x, y) => {
                const had = thing && `${thing.file}:${thing.index}`
                page({type: 'place', kind, id, x, y})
                await sleep(500)
                page({type: 'tool', tool: 'select'})
                // (Boxed until it's drawn; a click may go between small mushrooms.)
                await until(() => {
                    if (thing && `${thing.file}:${thing.index}` !== had && thing.texts.some(([k, v]) => k === 'type' && v === id)) return true
                    page({type: 'box', x0: x - 0.08, y0: y - 0.1, x1: x + 0.08, y1: y + 0.1})
                }, `${id} put`)
                return {file: thing.file, index: thing.index}
            }
            const things = [await put(0, 'CPms', -0.2, 0), await put(0, 'CPms', 0.1, 0.1), await put(0, 'CPms', 0.2, -0.2)]
            const pick = list => list.forEach((t, i) => page({type: 'select', ...t, adds: i > 0}))
            pick(things)
            let f = await handles()
            check(f.handles && ['x-', 'x+', 'y-', 'y+', 'corner++'].every(h => f.handles.places[h]), `three doodads: one frame round them (${Object.keys(f.handles?.places ?? {}).join(' ')})`)
            await shot('several')
            const was = sides(f)
            let at = f.handles.places['x+']
            let said = ''
            await pull(at, [at[0] + 0.03, at[1]], {}, async () => {
                said = (await handles()).said
                await shot('several-side')
            })
            let now = sides(await handles())
            check(now.right > was.right + 0.1 && near(now.left, was.left) && near(now.low, was.low) && near(now.high, was.high), `the right side pulled ("${said}"): ${shown(was.right)} to ${shown(now.right)}, the others stay`)
            await undo()
            now = sides(await handles())
            check(near(now.right, was.right, 1e-3) && near(now.left, was.left, 1e-3), 'one undo')
            at = f.handles.places['x+']
            await pull(at, [at[0] + 0.5, at[1]], {}, async () => { said = (await handles()).said })
            check(/One of them is at the most/.test(said), `stops at the limit: "${said}"`)
            await undo()
            // Each in place: they grow, not going apart.
            page({type: 'show', show: {around: false}})
            f = await handles()
            at = f.handles.places['corner++']
            await pull(at, [at[0] + 0.03, at[1] + 0.04], {}, async () => { said = (await handles()).said })
            const grown = sides(await handles())
            check(grown.right > was.right && grown.left < was.left && grown.right - was.right < 0.2, `each in place ("${said}"): ${shown(was.right)} to ${shown(grown.right)}`)
            await undo()
            page({type: 'show', show: {around: true}})
            // Saved as a group, let go, picked by its name: the same frame.
            page({type: 'group', action: 'new', name: 'Mushrooms'})
            await sleep(500)
            page({type: 'select', ...things[0]})
            f = await handles()
            check(near(sides(f).right - sides(f).left, 0.5, 0.45) && !near(sides(f).right, was.right, 0.1), 'one of them: its own frame')
            page({type: 'group', action: 'select', group: 0})
            f = await handles()
            check(near(sides(f).right, was.right, 1e-3) && near(sides(f).left, was.left, 1e-3), 'the group picked: the frame round it all')
            const ring = f.handles.ring
            mouse([['mousemove', ...ring[5]], ['mousedown', ...ring[5]], ...[8, 11, 14, 17, 21].map(i => ['mousemove', ...ring[i]])], {shift: true})
            await sleep(500)
            said = (await handles()).said
            await shot('group-ring')
            mouse([['mouseup', ...ring[21]], ['click', ...ring[21]]], {shift: true})
            now = sides(await handles())
            check(said === '90°' && near(now.right - now.left, was.high - was.low, 0.1), `the group turned by the ring: "${said}"`)
            await undo()
            // A destructable among them: the corners alone.
            const crate = await put(1, 'LTcr', 0.35, 0)
            pick([...things, crate])
            f = await handles()
            check(f.handles.places['corner++'] && !f.handles.places['x+'], 'with a destructable: the corners and the ring')
            at = f.handles.places['corner++']
            const [cx, cy] = f.handles.places['corner--']
            const before = sides(f)
            await pull(at, [at[0] + (at[0] - cx) * 0.1, at[1] + (at[1] - cy) * 0.1], {}, async () => { said = (await handles()).said })
            now = sides(await handles())
            check(now.right > before.right && now.high > before.high, `a corner pulled ("${said}")`)
            await shot('several-corner')
            await undo()
            page({type: 'group', action: 'delete', group: 0})
            for (let i = 0; i < 4; i++) await undo()
            heard.dispose()
        }},
        {name: 'doodad-height', editor: true, run: async () => {
            log('A doodad\'s height: typed, kept by a copy of it (Ctrl+C, Ctrl+V), given up by Reset Height (beside Z); a scale past its type\'s drawn as the game draws it, said')
            const page = m => we.panel.webview.postMessage(m)
            let thing = null
            const heard = we.panel.webview.onDidReceiveMessage(m => {
                if (m.type === 'thing') thing = m.thing
            })
            const field = name => thing?.fields.find(([n]) => n === name)?.[1]
            page({type: 'look', world: true, x: 0, y: 0, distance: 12, horizontal: 0, vertical: -0.6})
            page({type: 'place', kind: 0, id: 'CPms', x: -0.3, y: 0})
            await sleep(700)
            page({type: 'tool', tool: 'select'})
            page({type: 'show', show: {selection: true}})
            page({type: 'click', x: -0.3, y: 0.02})
            await until(() => field('fixed_z') === 0, 'a doodad on the ground picked')
            const ground = field('z')
            page({type: 'thingField', field: 'z', value: ground + 200})
            await until(() => field('fixed_z') === 1 && Math.abs(field('z') - ground - 200) < 0.1, 'its height given')
            await shot('raised')
            const first = thing.index
            page({type: 'copy'})
            await sleep(300)
            // (Held, a copy put isn't picked.)
            page({type: 'stamp', action: 'drop'})
            page({type: 'paste', x: 0.3, y: 0})
            await until(() => thing && thing.index !== first && field('fixed_z') === 1, 'its copy: its height given too')
            await shot('copied')
            page({type: 'resetHeight'})
            await until(() => field('fixed_z') === 0, 'Reset Height: the copy on the ground')
            await shot('reset')
            page({type: 'thingField', field: 'scale_x', value: 3})
            await until(() => field('scale_x') === 3, 'a scale past its type\'s kept')
            await sleep(500)
            await shot('scale-limit')
            for (let i = 0; i < 5; i++) page({type: 'button', id: 'undo'})
            await sleep(500)
            heard.dispose()
        }},
        {name: 'doodads', editor: true, run: async () => {
            log('Destructables placed with the button held: one at every free spot, what they cover shown; not on each other; several picked: a height typed goes to all (Set for all), one undo')
            const page = m => we.panel.webview.postMessage(m)
            let spot = null
            let covered = null
            let thing = null
            const heard = we.panel.webview.onDidReceiveMessage(m => {
                if (m.type === 'spot') spot = m
                if (m.type === 'footprints') covered = m.cells
                if (m.type === 'thing') thing = m.thing
            })
            const mouse = (events, more = {}) => page({type: 'mouse', events, ...more})
            // (Flat ground with nothing on it: 8 by 5 cells.)
            page({type: 'look', world: true, x: -4544, y: -7744, distance: 7, horizontal: 0, vertical: -1})
            page({type: 'tool', tool: 'place'})
            mouse([['click', 0, 0]], {on: '#tool-strip [data-tool="place"][data-kind="1"]'})
            await sleep(500)
            mouse([['click', 0, 0]], {on: '#object-list .object'})
            await sleep(300)
            mouse([['mousemove', -0.5, 0.5]])
            await until(() => spot?.width, 'what it would cover')
            check(spot.why === '', 'there is room')
            await shot('spot-free')
            mouse([['mousedown', -0.5, 0.5]])
            for (let x = -0.4; x <= 0.5; x += 0.1) {
                mouse([['mousemove', x, 0.5]])
                await sleep(60)
            }
            mouse([['mouseup', 0.5, 0.5]])
            await until(() => covered, 'what they cover told')
            await until(() => spot?.why, 'no room where the last one is')
            const first = covered
            await shot('stroke')
            // Over them again: nothing new.
            mouse([['mousedown', 0.5, 0.5], ['mousemove', 0, 0.5], ['mouseup', -0.5, 0.5]])
            await sleep(1000)
            check(covered === first, `over them again: none on another (${covered} cells)`)
            // Collisions off: on them, on the grid.
            page({type: 'show', show: {collisions: false}})
            mouse([['mousemove', 0, 0.5]])
            await until(() => spot?.why === '', 'collisions off: room on another')
            await shot('collisions-off')
            page({type: 'show', show: {collisions: true}})
            mouse([['mousemove', 0.01, 0.5]])
            await until(() => spot?.why, 'collisions on: none')
            page({type: 'tool', tool: 'select'})
            page({type: 'box', x0: -0.7, y0: 0.35, x1: 0.7, y1: 0.7})
            await until(() => thing?.fields.length, 'picked')
            await sleep(500)
            await shot('picked')
            const z = () => thing.fields.find(([n]) => n === 'z')[1]
            const was = z()
            page({type: 'show', show: {typed: 'set'}})
            page({type: 'thingField', field: 'z', value: was + 200})
            await until(() => z() === was + 200, 'the height set')
            await shot('raised')
            page({type: 'button', id: 'undo'})
            await until(() => z() === was, 'one undo')
            page({type: 'show', show: {typed: 'add'}})
            // A destructable's scale is one, a doodad's three; both picked: both.
            const fields = () => thing.fields.map(([n]) => n).filter(n => n.startsWith('scale')).join(' ')
            check(fields() === 'scale', 'a destructable has one scale')
            page({type: 'show', show: {selection: true}})
            await shot('scale-destructables')
            page({type: 'tool', tool: 'place'})
            mouse([['click', 0, 0]], {on: '#tool-strip [data-tool="place"][data-kind="0"]'})
            await sleep(500)
            mouse([['click', 0, 0]], {on: '#object-list .object'})
            await sleep(300)
            mouse([['mousedown', 0, -0.3], ['mouseup', 0, -0.3]])
            await sleep(700)
            page({type: 'tool', tool: 'select'})
            page({type: 'box', x0: -0.05, y0: -0.4, x1: 0.05, y1: -0.2})
            await until(() => fields() === 'scale_x scale_y scale_z', 'a doodad\'s three')
            await shot('scale-doodad')
            page({type: 'box', x0: -0.7, y0: -0.4, x1: 0.7, y1: 0.7})
            await sleep(800)
            await shot('scale-both')
            heard.dispose()
        }},
        {name: 'imports', run: async () => {
            log('war3map.imp opened: its files as a tree, that nothing needs it, only to look at; its button deletes it (in a folder root and in a map) and closes the page, the files stay')
            const {registerImports} = require('../imports')
            const list = ['war3mapImported\\Icon.blp', 'Building\\House.mdx', 'Building\\Doors\\Door.mdx', 'building\\Barn.mdx', 'Top.txt']
            const bytes = Buffer.concat([Buffer.from([1, 0, 0, 0, list.length, 0, 0, 0]), ...list.map(f => Buffer.from(`\x0d${f}\0`))])
            const inMap = name => vscode.Uri.file(path.join(map, name)).with({scheme: 'wc3map'})
            fs.mkdirSync(path.join(root, 'folder', 'Building'), {recursive: true})
            const inFolder = name => vscode.Uri.file(path.join(root, 'folder', name))
            for (const at of [inFolder, inMap]) {
                await vscode.workspace.fs.writeFile(at('Top.txt'), Buffer.from('top'))
                await vscode.workspace.fs.writeFile(at('war3map.imp'), bytes)
                await vscode.commands.executeCommand('vscode.open', at('war3map.imp'))
                const view = await until(() => registerImports.views.get(at('war3map.imp').toString()), 'the page open')
                const html = await until(() => view.panel.webview.html, 'the page shown')
                check(/safe to delete/.test(html) && !/<input|<textarea/.test(html), 'said to be of no use, nothing to edit')
                check(list.every(f => html.includes(f)) && html.split('<details').length === 4, 'the files in three folders, a name in any case one')
                await shot(`imports-${at === inMap ? 'map' : 'folder'}`)
                await view.said({type: 'open', path: 'Top.txt'})
                await until(() => vscode.window.activeTextEditor?.document.getText() === 'top', 'a file opened from the tree')
                await view.said({type: 'delete', yes: true})
                await until(() => !registerImports.views.size, 'the page closed')
                const there = name => vscode.workspace.fs.stat(at(name)).then(() => true, () => false)
                check(!await there('war3map.imp') && await there('Top.txt'), 'the list deleted, its file there')
                await vscode.commands.executeCommand('workbench.action.closeAllEditors')
            }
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
