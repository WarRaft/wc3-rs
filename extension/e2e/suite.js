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
const CURRENT = ['frames']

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
        {name: 'frames', run: async () => {
            log('Test Map with Layers: the game\'s frames in "WC3 Frames" (wc3-run\'s WC3RUN_INSPECT), their points, textures, text and models, a simple frame\'s regions, a frame selected there told to the game, one picked in the layers view selected there. Run with WC3_RUN (a wc3-run with the inspector), WC3RUN_ACTIVE=1, WC3RUN_SHOT, WC3RUN_SHOT_FRAME (in the game) and WC3RUN_LAYERS_PICK (a point in the layers window)')
            const frames = api.frames
            await vscode.commands.executeCommand('wc3.testMapLayers', manifest)
            const tree = () => [...frames.byId.values()]
            await until(() => tree().some(f => f.name === 'ResourceBarGoldText' && /^\d+$/.test(f.text)) && tree().some(f => f.name === 'AllianceTitle'), 'the game\'s frames in the game: the gold\'s text, the alliances\' dialog', 180000)
            const all = tree()
            log(`  ${all.length} frames, ${all.filter(f => f.visible).length} shown, tops: ${frames.getChildren().map(f => f.name || f.class).join(', ')}`)
            check(frames.getChildren().length > 0 && all.every(f => f.parent === 0 || frames.byId.has(f.parent)), 'a tree: each frame\'s parent known or a top')
            await vscode.commands.executeCommand('wc3.frames.focus')
            const bar = all.find(f => f.name === 'ResourceBarFrame')
            check(!!bar && bar.simple && bar.class === 'CResourceBar', `ResourceBarFrame a simple frame, CResourceBar: ${JSON.stringify(bar)}`)
            const tiles = all.filter(f => f.parent === all.find(c => c.name === 'ConsoleUI').id && f.class === 'CSimpleTexture')
            log(`  ConsoleUI's textures: ${tiles.map(t => `${t.textures[0]?.file} ${frames.setPoint(t.points[0])}`).join('; ')}`)
            check(tiles.length > 0 && tiles.every(t => t.layer === 2 && /HumanUITile0\d\.blp$/.test(t.textures[0]?.file) && t.points.length > 0), 'ConsoleUI\'s regions: its tiles, their files and points')
            const gold = all.find(f => f.name === 'ResourceBarGoldText')
            check(gold?.class === 'CSimpleFontString' && /^\d+$/.test(gold.text), `the gold's text: ${JSON.stringify(gold?.text)}`)
            const title = all.find(f => f.name === 'AllianceTitle')
            check(title?.text === 'Alliances', `a CTextFrame's text: ${JSON.stringify(title?.text)}`)
            const sprites = all.filter(f => f.model)
            log(`  models: ${[...new Set(sprites.map(f => f.model))].join(', ')}`)
            check(sprites.length > 0 && sprites.every(f => /\.md[lx]$/i.test(f.model)), 'the sprites\' models')
            const back = all.find(f => f.class === 'CBackdropFrame' && f.textures.length === 2)
            check(!!back && back.textures[0].field === 'BackdropBackground' && back.textures[1].field === 'BackdropEdgeFile', `a backdrop's background and edge: ${JSON.stringify(back?.textures)}`)
            const said = frames.view.onDidChangeSelection(e => log(`  selection: ${e.selection.map(f => f.name || f.class).join(', ')}`))
            await frames.view.reveal(bar, {select: true, focus: true, expand: true})
            check(frames.view.selection[0]?.id === bar.id, 'selected in the view (and told to the game)')
            await shot('frames-selected')
            const picked = await until(() => frames.view.selection[0]?.name === 'ConsoleUI' && frames.view.selection[0], 'ConsoleUI picked in the layers view (WC3RUN_LAYERS_PICK at WC3RUN_SHOT_FRAME), selected here', 120000)
            said.dispose()
            check(true, `the layers view's pick selected here: ${picked.name || picked.class}`)
            await shot('frames-picked')
            await frames.view.reveal(tiles[0], {select: false, focus: false, expand: true})
            await shot('frames-console-regions')
            await vscode.commands.executeCommand('workbench.action.terminal.killAll')
            await until(() => frames.byId.size === 0, 'the tree gone with the game', 30000)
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
