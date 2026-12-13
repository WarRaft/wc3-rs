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
const CURRENT = ['console-move', 'console-view']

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
        {name: 'console-view', run: async () => {
            log('Console: the game\'s console as the map\'s units have it, without the game: a unit picked, the building menu, a hero\'s skills, another skin; the map\'s files changed, read anew, two buttons on one place said. Run with the UI repo\'s map (run.js ../../UI/build/scene.w3x)')
            await vscode.commands.executeCommand('wc3.console.view', manifest)
            const view = api.consoleViews.get(manifest.fsPath)
            check(!!view, 'the view "Console" open')
            await until(() => view.data, 'the console made', 60000)
            const buttons = () => view.data.nodes.filter(n => /ORIGIN_FRAME_COMMAND_BUTTON/.test(n.code ?? '') && n.shown).map(n => n.about.id)
            const text = name => view.data.nodes.find(n => n.name === name)?.draw?.text
            /** A unit of the map picked, by its id. */
            const pick = async (id, card = '') => {
                await view.said({type: 'show', frame: String(view.data.units.find(u => u.id === id).index)})
                if (card) await view.said({type: 'card', card})
            }
            await pick('hpea')
            check(text('SimpleNameValue') === 'Peasant', `the peasant's name: ${text('SimpleNameValue')}`)
            check(buttons().join() === 'CmdMove,CmdStop,CmdHoldPos,CmdAttack,CmdPatrol,CmdBuildHuman,Ahar,Amil,Ahrp', `its commands: ${buttons()}`)
            await sleep(2500)
            await shot('console-peasant')
            await view.said({type: 'card', card: 'build'})
            check(buttons().includes('htow') && buttons().includes('CmdCancel'), `its building menu: ${buttons()}`)
            await sleep(800)
            await shot('console-build')
            await pick('Hpal', 'skills')
            check(buttons().sort().join() === 'AHad,AHds,AHhb,AHre,CmdCancel', `the Paladin's skills: ${buttons()}`)
            await pick('Hpal')
            await sleep(800)
            await shot('console-paladin')
            // Its portrait and the clock, as the page was given them.
            const {portrait, clock} = view.sprites
            check(/HeroPaladin_portrait\.mdx$/i.test(portrait?.path) && portrait.camera && portrait.variants.every(v => /^portrait( - \d+)?$/i.test(v.name)), `the Paladin's portrait: ${JSON.stringify({path: portrait?.path, variants: portrait?.variants, errors: portrait?.errors, error: portrait?.error})}`)
            check(/HumanUI-TimeIndicator/i.test(clock?.path) && clock.hour === 12 && !clock.errors.length, `the humans' clock at noon: ${JSON.stringify({path: clock?.path, hour: clock?.hour, errors: clock?.errors})}`)
            for (const id of ['hfoo', 'Hamg', 'hbar', 'ntav', 'ngol']) {
                if (!view.data.units.some(u => u.id === id)) continue
                await pick(id)
                await until(() => view.data.units[0] && view.sprites.portrait?.path !== portrait.path, `the portrait of ${id}`, 5000)
                await sleep(800)
                await shot(`console-portrait-${id}`)
            }
            await pick('Hpal')
            await view.post({type: 'hour', hour: 0})
            await until(() => view.sprites.clock?.hour === 0, 'the clock at midnight', 5000)
            await sleep(500)
            await shot('console-midnight')
            await view.said({type: 'race', race: 'Orc'})
            check(view.data.textures.some(t => /Orc/i.test(t)), 'the orcs\' skin')
            await sleep(1500)
            await shot('console-orc')
            await view.said({type: 'race', race: 'Human'})
            await pick('hbar')
            check(view.data.problems.length === 0, `the barracks with no problems: ${JSON.stringify(view.data.problems)}`)
            // A root over the map: its Barracks train a Peasant too.
            const over = path.join(root, 'over')
            fs.mkdirSync(over, {recursive: true})
            const int = v => { const b = Buffer.alloc(4); b.writeInt32LE(v); return b }
            fs.writeFileSync(path.join(over, 'war3map.w3u'), Buffer.concat([int(2), int(1), Buffer.from('hbar'), int(0), int(1), Buffer.from('utra'), int(3), Buffer.from('hpea,hfoo,hrif\0'), int(0), int(0)]))
            fs.writeFileSync(manifest.fsPath, fs.readFileSync(manifest.fsPath, 'utf8').replace('root=map.w3x\n', 'root=map.w3x\nroot=over\n'))
            await until(() => view.data.problems.length, 'the files saved: the console read anew', 15000)
            check(/Footman \(hfoo\).*0,0.*Peasant \(hpea\)'s/.test(view.data.problems[0].message), `two units on one place said: ${view.data.problems[0].message}`)
            check(buttons().slice(0, 9).includes('hpea'), `the Peasant trained: ${buttons()}`)
            await sleep(800)
            await shot('console-collision')
            view.panel.dispose()
            await until(() => !api.consoleViews.has(manifest.fsPath), 'closed', 5000)
        }},
        {name: 'console-move', run: async () => {
            log('Console: its frames moved by the map\'s code: a function made for them, frames dragged, resized and hidden in the view written to it and shown by it, its text typed, an undo, a frame put back. Run with the UI repo\'s map')
            const was = fs.readFileSync(manifest.fsPath, 'utf8')
            fs.mkdirSync(path.join(root, 'src'), {recursive: true})
            fs.writeFileSync(manifest.fsPath, was.replace('\n[build]\n', '\n[code]\nsources=src\n\n[build]\nscript=jvm\n'))
            await vscode.commands.executeCommand('wc3.console.view', manifest)
            const view = api.consoleViews.get(manifest.fsPath)
            await until(() => view.data, 'the console made', 60000)
            await view.said({type: 'show', frame: String(view.data.units.find(u => u.id === 'Hpal').index)})
            const node = code => view.data.nodes.find(n => n.code === code)
            const origin = (kind, i = 0) => `BlzGetOriginFrame(ORIGIN_FRAME_${kind}, ${i})`
            const [bar, button, minimap, gold] = [origin('COMMAND_BAR'), origin('COMMAND_BUTTON', 1), origin('MINIMAP'), 'BlzGetFrameByName("ResourceBarFrame", 0)']
            const near = (a, b) => a.every((v, i) => Math.abs(v - b[i]) < 2e-4)
            await view.said({type: 'place', change: {node: 1, points: []}}).then(() => check(false, 'no function: refused'), e => check(/Moved by/.test(e.message), `no function: ${e.message}`))
            const file = path.join(root, 'src', 'console.j')
            await view.make(file, 'ConsoleFrames')
            check(view.mover?.name === 'ConsoleFramesLibrary.ConsoleFrames' && fs.existsSync(file), `the function made: ${JSON.stringify(view.mover)}`)
            check(view.data.moves?.hold === true, 'its moves read, the jvm\'s FrameHold there')
            const document = await vscode.workspace.openTextDocument(file)
            /** Dragged in the page, as its mouse does. */
            const drag = async (code, by, hold = [1, 1, 1, 1]) => {
                const {version} = document
                view.post({type: 'test', code, by, hold})
                await until(() => document.version > version && node(code).moved, `${code} moved`, 8000)
                await sleep(200)
            }
            const at = {}
            for (const c of [bar, button, minimap]) at[c] = node(c).rect
            await drag(bar, [-0.1, 0.15])
            check(near(node(bar).rect, at[bar].map((v, i) => v + [-0.1, 0.15][i % 2])), `the command bar there: ${node(bar).rect}`)
            check(near(node(button).rect, at[button].map((v, i) => v + [-0.1, 0.15][i % 2])), 'its buttons with it')
            await drag(button, [0, 0.05])
            check(document.getText().includes(`call FrameHold(${button}, FRAME_HOLD_POINTS, true)`), 'a command button, which the game places again: held')
            await drag(minimap, [0.05, 0.05], [0, 0, 1, 1])
            check(near(node(minimap).rect, at[minimap].map((v, i) => v + (i > 1 ? 0.05 : 0))), `the minimap bigger: ${node(minimap).rect}`)
            log(document.getText())
            await view.reveal()
            await sleep(1500)
            await shot('console-moved')
            // The same frame again: its own calls.
            const lines = document.lineCount
            await drag(bar, [0.02, 0])
            check(document.lineCount === lines, 'moved again: no new lines')
            // Typed.
            const edit = new vscode.WorkspaceEdit()
            const line = document.getText().split('\n').findIndex(l => l.includes('SetPoint(' + bar))
            const text = document.lineAt(line).text
            edit.replace(document.uri, document.lineAt(line).range, text.replace(/, [-\d.]+, [-\d.]+\)$/, ', -0.2, 0.2)'))
            await vscode.workspace.applyEdit(edit)
            await until(() => near([node(bar).rect[2], node(bar).rect[1]], [0.6, 0.2]), 'the text typed: the frame follows', 5000)
            // Half a line: the last picture stays, the error said.
            const before = view.data
            const half = new vscode.WorkspaceEdit()
            half.insert(document.uri, new vscode.Position(line, text.length), '(')
            await vscode.workspace.applyEdit(half)
            await sleep(400)
            check(view.data === before, 'text that doesn\'t parse: the last picture')
            await view.said({type: 'undo'})
            await until(() => view.data !== before, 'undone: read again', 5000)
            const index = code => view.data.nodes.findIndex(n => n.code === code)
            await view.said({type: 'place', change: {node: index(gold) < 0 ? index(origin('RESOURCE_BAR')) : index(gold), visible: false}})
            await until(() => document.getText().includes('BlzFrameSetVisible') && view.data.nodes.some(n => n.moved && !n.shown), 'the resource bar hidden', 5000)
            await view.said({type: 'place', change: {node: index(minimap), back: true}})
            await until(() => !node(minimap).moved && near(node(minimap).rect, at[minimap]), 'the minimap put back', 5000)
            check(!document.getText().includes('ORIGIN_FRAME_MINIMAP'), 'its calls gone')
            await sleep(800)
            await shot('console-moved-2')
            await document.save()
            await until(() => view.movers.some(f => f.name === 'ConsoleFramesLibrary.ConsoleFrames'), 'the project\'s functions listed', 5000)
            fs.copyFileSync(file, path.join(out, 'console.j'))
            await view.said({type: 'mover'})
            check(!view.data.moves && near(node(bar).rect, at[bar]), 'nothing picked: the game\'s places')
            view.panel.dispose()
            await vscode.commands.executeCommand('workbench.action.closeAllEditors')
            fs.writeFileSync(manifest.fsPath, was)
        }},
        {name: 'edit-ui', run: async () => {
            log('Edit UI: the game started with the layers view and the tab of its frames; changes made in the game (shown, text, textures, a model, points) from the tab\'s session and through the bridge (the MCP tools\' ui.*), the code of them, a frame picked in the layers view selected in the tab, one dragged there, one resized by a corner there, one by a side, a frame\'s changes undone. Run with WC3_RUN (a wc3-run with the inspector), WC3RUN_ACTIVE=1, WC3RUN_SHOT, WC3RUN_SHOT_FRAME (in the game) and WC3RUN_LAYERS_PICK (a point on the console in the layers window), WC3RUN_LAYERS_DRAG (from it to the right), WC3RUN_LAYERS_RESIZE=ResourceBarFrame,dx,dy;UpperButtonBarMenuButton,dx,0,RIGHT')
            const ui = api.uiEditor
            await vscode.commands.executeCommand('wc3.editUi', manifest)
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
            const [one, hidden, madeByMcp] = await mcp([['ui_frames', {frame: 'ResourceBarFrame'}], ['ui_set', {frame: 'UpperButtonBarQuestsButton', visible: false}], ['ui_code', {}]])
            log(`  ui_frames: ${one.content[0].text.slice(0, 300)}`)
            check(!one.isError && JSON.parse(one.content[0].text).frame.points[0].to === 'ConsoleUI', 'wc3 mcp\'s ui_frames: ResourceBarFrame\'s point to ConsoleUI')
            check(!hidden.isError && JSON.parse(hidden.content[0].text).frame.visible === false, 'wc3 mcp\'s ui_set: UpperButtonBarQuestsButton hidden')
            check(!madeByMcp.isError && madeByMcp.content[0].text.includes('BlzGetFrameByName("UpperButtonBarQuestsButton", 0)'), 'wc3 mcp\'s ui_code: its change too')
            check(madeByMcp.content[0].text.includes(`call BlzFrameSetTexture(f, "ReplaceableTextures\\\\CommandButtons\\\\BTNFootman", 0, true)`), 'the JASS of the background')
            check(madeByMcp.content[0].text.includes('BTNGrunt.blp'), 'the FDF of the tile')
            check(madeByMcp.content[0].text.includes('WarCraftIIILogo.mdl'), 'the code of the model')
            await shot('edit-ui-changed')
            // A pick in the layers view selects in the tab.
            await until(() => ui.byId.get(ui.selected)?.name === 'ConsoleUI', 'ConsoleUI picked in the layers view, selected in the tab', 120000)
            check(true, 'the layers view\'s pick selected in the tab')
            // A drag in the layers view (WC3RUN_LAYERS_DRAG, from the
            // pick's point to the right): ConsoleUI's points moved as
            // much, a change of the tab's.
            const consoleId = by('ConsoleUI').id
            await until(() => ui.changes.get(consoleId)?.points, 'ConsoleUI dragged in the layers view', 60000)
            const was = ui.before.get(consoleId).points, now = ui.changes.get(consoleId).points
            log(`  ConsoleUI: ${JSON.stringify(was)} -> ${JSON.stringify(now)}`)
            const dx = now[0].x - was[0].x
            check(dx > 0.01 && now.every((p, i) => Math.abs(p.x - was[i].x - dx) < 1e-4 && Math.abs(p.y - was[i].y - (now[0].y - was[0].y)) < 1e-4 && p.to === was[i].to), `ConsoleUI dragged: each point moved by ${dx.toFixed(4)}, set to the same`)
            await until(() => Math.abs(by('ConsoleUI').rect[0] - dx) < 0.01, 'the game\'s tree showing it moved', 20000)
            check(require('../ui-editor').code(ui.byId, ui.changes).jass.includes('BlzGetFrameByName("ConsoleUI", 0)'), 'the drag in the JASS')
            // Resized by a corner (WC3RUN_LAYERS_RESIZE=ResourceBarFrame,…:
            // its BOTTOMRIGHT handle dragged once it's selected): the
            // corner across kept, its size its own.
            const bar2 = by('ResourceBarFrame')
            const [l0, b0, r0, t0] = bar2.rect, size0 = bar2.size
            ui.select(bar2.id)
            await until(() => ui.changes.get(bar2.id)?.size, 'ResourceBarFrame resized in the layers view', 60000)
            await until(() => by('ResourceBarFrame').rect[2] !== r0, 'the game\'s tree showing it resized', 20000)
            const [l1, b1, r1, t1] = by('ResourceBarFrame').rect
            log(`  ResourceBarFrame: [${bar2.rect}] ${JSON.stringify(size0)} -> [${l1},${b1},${r1},${t1}] ${JSON.stringify(ui.changes.get(bar2.id).size)}, ${JSON.stringify(ui.changes.get(bar2.id).points)}`)
            check(Math.abs(l1 - l0) < 2e-3 && Math.abs(t1 - t0) < 2e-3 && r1 > r0 + 0.01 && b1 < b0 - 0.005, 'ResourceBarFrame resized by its BOTTOMRIGHT corner: its TOPLEFT kept')
            const size1 = ui.changes.get(bar2.id).size
            check(Math.abs(size1[0] - (r1 - l1)) < 2e-3 && Math.abs(size1[1] - (t1 - b1)) < 2e-3, `its size the new one's: ${size1}`)
            // Resized by a side (…;UpperButtonBarMenuButton,120,0,RIGHT):
            // that edge alone, the others kept.
            const menu = by('UpperButtonBarMenuButton')
            const [ml, mb, mr, mt] = menu.rect
            ui.select(menu.id)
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
