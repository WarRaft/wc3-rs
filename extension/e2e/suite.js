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
const CURRENT = ['mcp-frames']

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
        {name: 'icons', run: async () => {
            log('As Icon: a picture of the icons folder, every set made of it; a set of the project extending classic with a parameter; the settings changed on the page written into its .bni, the preview following')
            const icons = path.join(root, 'icons')
            fs.rmSync(icons, {recursive: true, force: true})
            fs.mkdirSync(path.join(icons, 'sets', 'gilded'), {recursive: true})
            // A 128x128 TGA: rings of colour; written as PNG by Convert Images.
            const tga = Buffer.alloc(18 + 128 * 128 * 4)
            tga.set([0, 0, 2], 0)
            tga.writeUInt16LE(128, 12)
            tga.writeUInt16LE(128, 14)
            tga.set([32, 0x28], 16)
            for (let y = 0; y < 128; y++) for (let x = 0; x < 128; x++) {
                const r = Math.hypot(x - 64, y - 64)
                tga.set([40 + (r * 3) % 200, 120, 255 - (r * 4) % 255, 255], 18 + (y * 128 + x) * 4)
            }
            fs.writeFileSync(path.join(icons, 'Fireball.tga'), tga)
            await vscode.commands.executeCommand('wc3.image.convert', vscode.Uri.file(icons), [vscode.Uri.file(path.join(icons, 'Fireball.tga'))], {to: 'png'})
            fs.rmSync(path.join(icons, 'Fireball.tga'))
            // A gold border for the project's own set.
            const frame = Buffer.alloc(18 + 64 * 64 * 4)
            frame.set([0, 0, 2], 0)
            frame.writeUInt16LE(64, 12)
            frame.writeUInt16LE(64, 14)
            frame.set([32, 0x28], 16)
            for (let y = 0; y < 64; y++) for (let x = 0; x < 64; x++) {
                const edge = Math.min(x, y, 63 - x, 63 - y) < 5
                frame.set(edge ? [0, 190, 255, 255] : [0, 0, 0, 0], 18 + (y * 64 + x) * 4)
            }
            fs.writeFileSync(path.join(icons, 'sets', 'gilded', 'gold.tga'), frame)
            fs.writeFileSync(path.join(icons, 'sets', 'gilded', 'set.bni'), '[set]\nname=gilded\ntitle=Gilded\nextends=classic\n\n[params]\nshine=1,1,1.6\n\n[BTN]\npath=ReplaceableTextures\\CommandButtons\\BTN%name%.blp\nfit=64\nbrightness=%shine%\noverlay=gold.tga\n')
            const picture = vscode.Uri.file(path.join(icons, 'Fireball.png'))
            await vscode.commands.executeCommand('vscode.open', picture)
            const view = await until(() => api.imageViews.get(picture.toString()), 'the viewer open')
            await sleep(1500)
            await view.receive({type: 'icons'})
            const p = view.preview
            check(p && p.inSource && p.set === 'classic', `in the icons folder, made with classic by default: ${JSON.stringify({inSource: p?.inSource, set: p?.set, error: p?.error})}`)
            check(p.sets.map(s => s.name).join(',') === 'classic,reforged,gilded', `the sets: ${p.sets.map(s => s.name)}`)
            check(p.sets.every(s => s.issues.length === 0 && s.variants.every(v => v.png)), 'every variant of every set made')
            check(p.sets[2].variants.map(v => v.name).join(',') === 'BTN,DISBTN,PASBTN,DISPASBTN,ATC,DISATC', "gilded's BTN in classic's place")
            await view.receive({type: 'iconSetting', key: 'set', value: 'gilded'})
            await view.receive({type: 'iconSetting', key: 'shine', value: '1.6'})
            const bni = fs.readFileSync(path.join(icons, 'Fireball.bni'), 'utf8')
            check(bni === '[icon]\nset=gilded\nshine=1.6\n', `Fireball.bni written: ${JSON.stringify(bni)}`)
            check(view.preview.set === 'gilded' && view.preview.sets[2].params[0].value === '1.6', 'the preview follows it')
            // The page itself in As Icon: the button.
            await vscode.commands.executeCommand('workbench.action.closeAllEditors')
            await vscode.commands.executeCommand('vscode.open', picture)
            const again = await until(() => api.imageViews.get(picture.toString()), 'the viewer open again')
            await sleep(1500)
            again.show('icon')
            await until(() => again.preview, 'the page asked for its icons')
            await sleep(1500)
            await shot('icons')
            await vscode.commands.executeCommand('workbench.action.closeAllEditors')
            fs.rmSync(icons, {recursive: true, force: true})
        }},
        {name: 'image-tools', run: async () => {
            log('The viewer: Remove Background as you set it (the network once, the cut again as settings change, a sticker), saved with its settings; Edit, saved into the file')
            const dir = path.join(root, 'tools')
            fs.rmSync(dir, {recursive: true, force: true})
            fs.mkdirSync(dir, {recursive: true})
            // 256x256 TGA, top row first: a red disc on white.
            const tga = Buffer.alloc(18 + 256 * 256 * 4)
            tga.set([0, 0, 2], 0)
            tga.writeUInt16LE(256, 12)
            tga.writeUInt16LE(256, 14)
            tga.set([32, 0x28], 16)
            for (let y = 0; y < 256; y++) for (let x = 0; x < 256; x++) {
                const inside = Math.hypot(x - 128, y - 128) < 70
                tga.set(inside ? [30, 30, 220, 255] : [250, 250, 250, 255], 18 + (y * 256 + x) * 4)
            }
            const picture = vscode.Uri.file(path.join(dir, 'Disc.tga'))
            fs.writeFileSync(picture.fsPath, tga)
            const config = vscode.workspace.getConfiguration('wc3.rmbg')
            await config.update('model', 'u2netp', true)
            await vscode.commands.executeCommand('vscode.open', picture)
            const view = await until(() => api.imageViews.get(picture.toString()), 'the viewer open')
            await sleep(1500)
            view.show('cutout')
            await until(() => view.cut, 'the picture cut', 180000)
            check(!view.cut.error && view.cut.width === 256 && view.cut.ms > 0, `cut by the network: ${JSON.stringify(view.cut)}`)
            const cut = {model: 'u2netp', threshold: 200, binary: false, sticker: true, stickerWidth: 10, stickerFeather: 1.5, stickerColor: '#ffd000', stickerPad: true}
            view.cut = null
            await view.receive({type: 'cutout', cut})
            check(view.cut && view.cut.width === 256 + 2 * 12 && view.cut.ms === 0, `cut again with a sticker, the network not run: ${JSON.stringify(view.cut)}`)
            await sleep(800)
            await shot('cutout-sticker')
            await view.receive({type: 'cutoutSave', cut})
            check(fs.existsSync(path.join(dir, 'Disc.nobg.png')), 'saved beside it as Disc.nobg.png')
            const now = vscode.workspace.getConfiguration('wc3.rmbg')
            check(now.get('sticker') === true && now.get('threshold') === 200 && now.get('stickerColor') === '#ffd000', 'its settings are Remove Background\'s now')
            view.show('edit')
            await sleep(1500)
            view.hover('edit-right')
            await sleep(1000)
            await shot('edit-tooltip')
            view.show('cutout')
            await sleep(1500)
            view.hover('remove-background')
            await sleep(1000)
            await shot('cutout-tooltip')
            view.show('edit')
            await sleep(800)
            // What Edit saves: a 2x2 into the TGA itself.
            await view.receive({type: 'editSave', as: false, width: 2, height: 2, rgba: new Uint8Array([255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 255, 128])})
            const saved = fs.readFileSync(picture.fsPath)
            check(saved[2] === 2 && saved.readUInt16LE(12) === 2 && saved.readUInt16LE(14) === 2, 'Edit saved into the file, still a TGA')
            for (const k of ['model', 'threshold', 'sticker', 'stickerColor']) await config.update(k, undefined, true)
            await vscode.commands.executeCommand('workbench.action.closeAllEditors')
            fs.rmSync(dir, {recursive: true, force: true})
        }},
        {name: 'new-project', run: async () => {
            log('New Project: an empty one (wc3.bni saying what each section is, map/, src/, icons/); from a map, kept as the root or made a folder')
            const game = /game=(.*)/.exec(fs.readFileSync(manifest.fsPath, 'utf8'))[1].replace(/^"|"$/g, '')
            const empty = path.join(root, 'proj-empty')
            fs.rmSync(empty, {recursive: true, force: true})
            fs.mkdirSync(empty)
            await vscode.commands.executeCommand('wc3.project.new', {folder: empty, game})
            const text = fs.readFileSync(path.join(empty, 'wc3.bni'), 'utf8')
            check(/^\[project\]$/m.test(text) && text.includes('root=map') && text.includes('sources=src') && text.includes('source=icons') && text.includes('// The map: its roots'), 'wc3.bni with each section said')
            check(['map', 'src', 'icons', '.gitignore'].every(n => fs.existsSync(path.join(empty, n))), 'map/, src/, icons/, .gitignore')
            for (const keep of [true, false]) {
                const dir = path.join(root, `proj-map-${keep ? 'kept' : 'folder'}`)
                fs.rmSync(dir, {recursive: true, force: true})
                fs.mkdirSync(dir)
                fs.copyFileSync(map, path.join(dir, 'Hero.w3x'))
                await vscode.commands.executeCommand('wc3.project.fromMap', vscode.Uri.file(path.join(dir, 'Hero.w3x')), {game: null, keep})
                const bni = fs.readFileSync(path.join(dir, 'wc3.bni'), 'utf8')
                if (keep) check(/^root=Hero\.w3x$/m.test(bni) && bni.includes('// game='), `kept: the map its root, the game later: ${/root=.*/.exec(bni)}`)
                else check(/^root=Hero$/m.test(bni) && fs.existsSync(path.join(dir, 'Hero', 'war3map.w3e')), `a folder: its root, the map's files in it: ${bni.match(/root=.*/g)}`)
            }
            await vscode.commands.executeCommand('vscode.open', vscode.Uri.file(path.join(empty, 'wc3.bni')))
            await sleep(1500)
            await shot('new-project')
            await vscode.commands.executeCommand('workbench.action.closeAllEditors')
            for (const d of ['proj-empty', 'proj-map-kept', 'proj-map-folder']) fs.rmSync(path.join(root, d), {recursive: true, force: true})
        }},
        {name: 'model-once', run: async () => {
            log('An animation played once: at its end it stops, Play shown; Play plays it again; the view stays where it was')
            const file = path.join(root, 'Footman.mdx')
            fs.copyFileSync('/private/tmp/claude-501/-Volumes-TrascendSSD-Work-wc3-rs/19889942-2af3-43cd-bb56-9048a95b0fb0/scratchpad/models/Units/Human/Footman/Footman.mdx', file)
            const uri = vscode.Uri.file(file).with({scheme: 'wc3obj'})
            await vscode.commands.executeCommand('vscode.openWith', uri, 'wc3.model')
            const views = api.modelViews
            const view = await until(() => views.get(uri.toString())?.rendered?.sequences?.length && views.get(uri.toString()), 'the model drawn', 60000)
            const death = view.rendered.sequences.findIndex(n => /^death/i.test(n))
            await vscode.commands.executeCommand('wc3.model.sequence', {uri: uri.toString(), index: death})
            await until(() => view.rendered.sequence === death, 'Death shown')
            await until(() => view.rendered.playing === false, 'stopped at its end', 15000)
            await sleep(1500)
            await shot('once-ended')
            check(view.rendered.playing === false, `at its end: stopped, Play shown (frame ${view.rendered.frame})`)
            await vscode.commands.executeCommand('wc3.model.test', {uri: uri.toString(), click: 'play'})
            await sleep(400)
            check(view.rendered.playing === true, 'Play: it plays again')
            await sleep(400)
            await shot('once-again')
            await until(() => view.rendered.playing === false, 'stopped at its end again', 15000)
            await vscode.commands.executeCommand('workbench.action.closeAllEditors')
            fs.rmSync(file, {force: true})
        }},
        {name: 'project-badge', run: async () => {
            log('A project\'s folder badged W3: dimmed while the server loads it, yellow once loaded')
            await until(() => api.loadingBadges.ready(), 'loaded', 120000)
            check(api.loadingBadges.projects().length > 0, `projects badged: ${api.loadingBadges.projects().map(p => p.split('/').pop())}`)
            await vscode.commands.executeCommand('workbench.view.explorer')
            await sleep(1000)
            await shot('badge')
        }},
        {name: 'grid-cut', run: async () => {
            log('Grid Cut: a sheet of 3x2 icons on black with margins, its grid guessed, the cells shown beside it, saved into a folder')
            const dir = path.join(root, 'sheet')
            fs.rmSync(dir, {recursive: true, force: true})
            fs.mkdirSync(dir)
            // 3 columns x 2 rows of 40x40 coloured squares, pitch 50, the first at 13,9; black around.
            const [w, h] = [170, 120]
            const tga = Buffer.alloc(18 + w * h * 4)
            tga.set([0, 0, 2], 0)
            tga.writeUInt16LE(w, 12)
            tga.writeUInt16LE(h, 14)
            tga.set([32, 0x28], 16)
            for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
                const [cx, cy] = [Math.floor((x - 13) / 50), Math.floor((y - 9) / 50)]
                const inside = x >= 13 && y >= 9 && cx < 3 && cy < 2 && (x - 13) % 50 < 40 && (y - 9) % 50 < 40
                tga.set(inside ? [60 * cx, 80 + 60 * cy, 200, 255] : [0, 0, 0, 255], 18 + (y * w + x) * 4)
            }
            const picture = vscode.Uri.file(path.join(dir, 'Sheet.tga'))
            fs.writeFileSync(picture.fsPath, tga)
            await vscode.commands.executeCommand('vscode.open', picture)
            const view = await until(() => api.imageViews.get(picture.toString()), 'the viewer open')
            await sleep(1500)
            view.show('grid')
            await sleep(1500)
            await shot('grid-guessed')
            view.overwriteCells()
            view.grid({})
            await until(() => view.cellsWritten, 'the cells written')
            const cells = fs.readdirSync(path.join(dir, 'Sheet_cells')).sort()
            check(cells.length === 6 && cells[0] === 'Sheet_1_1.png' && cells[5] === 'Sheet_2_3.png', `the guessed grid: 3x2 cells written: ${cells}`)
            view.cellsWritten = 0
            view.grid({ox: 0, cw: 85, oy: 0, ch: 60, skip: false, format: 'blp'})
            await until(() => view.cellsWritten, 'the cells written again')
            check(view.cellsWritten === 4 && fs.existsSync(path.join(dir, 'Sheet_cells', 'Sheet_2_2.blp')), `set by hand: 2x2 as BLP (${view.cellsWritten})`)
            await sleep(800)
            await shot('grid-set')
            // The offset moved right past a cell's room: the cell narrowed, its line on the picture.
            view.cellsWritten = 0
            view.grid({ox: 120, cw: 100, oy: 0, ch: 120, skip: false, format: 'png'})
            await until(() => view.cellsWritten, 'the narrowed cell written')
            const narrow = fs.readdirSync(path.join(dir, 'Sheet_cells')).filter(n => n.endsWith('.png'))
            check(view.cellsWritten === 1, `one cell of 50x120 (the picture's 170 less the offset): ${view.cellsWritten}`)
            await sleep(800)
            await shot('grid-narrowed')
            await vscode.commands.executeCommand('workbench.action.closeAllEditors')
            // The Explorer's: the folder's sheets, each its grid guessed (the cells cut before left alone).
            fs.copyFileSync(picture.fsPath, path.join(dir, 'Second.tga'))
            const r = await vscode.commands.executeCommand('wc3.image.gridCut', vscode.Uri.file(dir), [vscode.Uri.file(dir)], {grid: 'guess', format: 'tga', overwrite: true})
            check(r && r.sheets.length === 2 && r.written === 12 && r.failed.length === 0, `the Explorer's: 2 sheets, 12 cells: ${JSON.stringify(r)}`)
            check(fs.readdirSync(path.join(dir, 'Second_cells')).length === 6, 'Second_cells: 6')
            fs.rmSync(dir, {recursive: true, force: true})
        }},
        {name: 'jaina', run: async () => {
            log('A model with a helper flagged a bone (Cuber_Jaina.mdx of Work/maps/Code): read as text and drawn')
            const code = path.join(root, 'Code')
            fs.rmSync(code, {recursive: true, force: true})
            fs.cpSync('/Volumes/TrascendSSD/Work/maps/Code', code, {recursive: true, filter: s => !/\/(build|\.idea)$/.test(s)})
            const file = path.join(code, 'model', 'Cuber_Jaina.mdx')
            const uri = vscode.Uri.file(file).with({scheme: 'wc3obj'})
            await vscode.commands.executeCommand('vscode.openWith', uri, 'wc3.model')
            const view = await until(() => api.modelViews.get(uri.toString()), 'the view')
            await until(() => view.rendered, 'rendered', 60000).catch(() => null)
            await sleep(3000)
            const r = view.rendered
            check(r && !r.error && r.geosets === 3 && r.missing.length === 0 && r.sequences.length === 8, `drawn: ${r?.geosets} geosets, ${r?.sequences?.length} animations, missing textures ${JSON.stringify(r?.missing)}${r?.error ? `, error ${r.error}` : ''}`)
            await shot('jaina')
            await vscode.commands.executeCommand('workbench.action.closeAllEditors')
            fs.rmSync(code, {recursive: true, force: true})
        }},
        {name: 'model-frames', run: async () => {
            log('Frames: the animation recorded inside a frame set over the view, at a frame rate and a scale, as an animated WebP with its transparency')
            const file = path.join(root, 'Footman.mdx')
            fs.copyFileSync('/private/tmp/claude-501/-Volumes-TrascendSSD-Work-wc3-rs/19889942-2af3-43cd-bb56-9048a95b0fb0/scratchpad/models/Units/Human/Footman/Footman.mdx', file)
            const uri = vscode.Uri.file(file).with({scheme: 'wc3obj'})
            await vscode.commands.executeCommand('vscode.openWith', uri, 'wc3.model')
            const view = await until(() => api.modelViews.get(uri.toString())?.rendered?.sequences?.length && api.modelViews.get(uri.toString()), 'the model drawn', 60000)
            await vscode.commands.executeCommand('wc3.model.test', {uri: uri.toString(), framing: true, frameBox: {x: 0.3, y: 0.1, w: 0.4, h: 0.8}})
            await sleep(1500)
            await shot('frames-box')
            const out = path.join(root, 'frames-out')
            fs.rmSync(out, {recursive: true, force: true})
            fs.mkdirSync(out)
            await vscode.commands.executeCommand('wc3.model.test', {uri: uri.toString(), frames: {format: 'webp', fps: 12, scale: 1, quality: 0.9, angles: 1, transparent: true}, to: out})
            await until(() => view.framesWritten?.length, 'the WebP written', 120000)
            const webp = fs.readFileSync(view.framesWritten[0])
            const chunks = []
            for (let at = 12; at + 8 <= webp.length;) {
                const n = webp.readUInt32LE(at + 4)
                chunks.push(webp.toString('ascii', at, at + 4))
                at += 8 + n + (n & 1)
            }
            const frames = chunks.filter(c => c === 'ANMF').length
            const [w, h] = [webp.readUIntLE(24, 3) + 1, webp.readUIntLE(27, 3) + 1]
            check(webp.toString('ascii', 0, 4) === 'RIFF' && webp.toString('ascii', 8, 12) === 'WEBP' && chunks[0] === 'VP8X' && (webp[20] & 0x12) === 0x12, `an animated WebP with alpha: ${chunks.slice(0, 3)}`)
            check(frames > 5, `${frames} frames of ${w}x${h}, ${Math.round(webp.length / 1024)} KB`)
            const r = view.rendered
            log(`  frames said: ${JSON.stringify(r.frames)}`)
            await vscode.commands.executeCommand('workbench.action.closeAllEditors')
            fs.rmSync(file, {force: true})
        }},
        {name: 'mcp-frames', run: async () => {
            log('The MCP server\'s mdx_frames: the extension draws (its bridge), an animated WebP of Attack written, its first frame given back')
            const file = path.join(root, 'Footman.mdx')
            fs.copyFileSync('/private/tmp/claude-501/-Volumes-TrascendSSD-Work-wc3-rs/19889942-2af3-43cd-bb56-9048a95b0fb0/scratchpad/models/Units/Human/Footman/Footman.mdx', file)
            const out = path.join(root, 'mcp-frames')
            fs.rmSync(out, {recursive: true, force: true})
            const exe = path.join(__dirname, '..', 'bin', 'wc3-macos')
            const {spawn} = require('child_process')
            const mcp = spawn(exe, ['mcp'], {env: {...process.env, WC3_BRIDGE: api.bridge}, cwd: root})
            let buffer = ''
            const answers = []
            mcp.stdout.on('data', d => {
                buffer += d
                let at
                while ((at = buffer.indexOf('\n')) >= 0) {
                    answers.push(JSON.parse(buffer.slice(0, at)))
                    buffer = buffer.slice(at + 1)
                }
            })
            const ask = (id, method, params) => mcp.stdin.write(JSON.stringify({jsonrpc: '2.0', id, method, params}) + '\n')
            ask(1, 'initialize', {protocolVersion: '2024-11-05', capabilities: {}, clientInfo: {name: 'e2e', version: '1'}})
            ask(2, 'tools/call', {name: 'mdx_frames', arguments: {path: file, out, sequence: 'attack', fps: 10, camera: {yaw: 30, pitch: 15}}})
            const r = await until(() => answers.find(a => a.id === 2), 'mdx_frames answered', 180000)
            mcp.kill()
            const content = r.result?.content ?? []
            log(`  said: ${content.find(c => c.type === 'text')?.text ?? JSON.stringify(r).slice(0, 300)}`)
            check(!r.result?.isError && fs.readdirSync(out).includes('Footman_Attack_-_1.webp'), `the WebP written: ${fs.existsSync(out) ? fs.readdirSync(out) : 'nothing'}`)
            check(content.some(c => c.type === 'image'), 'its first frame given back')
            check(!vscode.window.tabGroups.all.some(g => g.tabs.some(t => t.input?.viewType === 'wc3.model')), 'the model closed again')
            fs.rmSync(file, {force: true})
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
