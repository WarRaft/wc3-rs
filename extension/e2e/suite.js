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
const CURRENT = ['project-in-folder', 'project-from-map', 'map-page-project']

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
        {name: 'map-page-project', run: async () => {
            log("A map's page says what it lacks to be worked on (a project, its game, being a root), the World Editor's button only when it has it")
            const game = fs.readFileSync(manifest.fsPath, 'utf8').match(/^game="?([^"\n]+)"?$/m)[1]
            const page = async file => {
                await vscode.commands.executeCommand('vscode.openWith', vscode.Uri.file(file), 'wc3.map')
                return until(() => api.mapPages.get(file)?.status && api.mapPages.get(file), `${path.basename(file)}'s page`)
            }
            const state = (file, want, why) => until(() => api.mapPages.get(file)?.status?.state === want, why).then(() => check(true, why))
            // Outside any project.
            const loose = path.join(out, 'loose')
            fs.rmSync(loose, {recursive: true, force: true})
            fs.mkdirSync(loose)
            const lone = path.join(loose, 'Lone.w3x')
            fs.copyFileSync(map, lone)
            await page(lone)
            await state(lone, 'none', 'no project: said')
            const lp = await until(() => api.mapPages.get(lone).shown?.ready || api.mapPages.get(lone).pageError, 'its info shown')
            const on = api.mapPages.get(lone).shown?.enabled
            check(on?.length === 0 && !api.mapPages.get(lone).pageError, `no project: every action off${api.mapPages.get(lone).pageError ? `, not: ${api.mapPages.get(lone).pageError}` : ` (on: ${on})`}`)
            await shot('map-page-no-project')
            // A project made, without a game.
            check(await vscode.commands.executeCommand('wc3.project.fromMap', vscode.Uri.file(lone), {game: null}) === loose, 'a project made of it, no game')
            const made = path.join(loose, 'map.w3x')
            await page(made)
            await state(made, 'noGame', 'no game: said')
            await shot('map-page-no-game')
            // Nothing watches: an action checks first. Refused while it
            // has no game, the notice shown again.
            const pg = api.mapPages.get(made)
            pg.receive({type: 'folder'})
            check(pg.refused === 'Not converted' && pg.status.state === 'noGame', 'Convert to Folder without a game: refused, said')
            // Its game written behind the page's back: the notice stays
            // until something's clicked; Choose the Game's Folder checks
            // first and asks nothing.
            const bni = path.join(loose, 'wc3.bni')
            const text = fs.readFileSync(bni, 'utf8')
            fs.writeFileSync(bni, text.replace(/^\/\/ game=.*$/m, `game=${JSON.stringify(game)}`))
            check(pg.status.state === 'noGame', 'written behind its back: not seen yet')
            pg.receive({type: 'game'})
            await state(made, 'ok', "Choose the Game's Folder: checked first, the game there, nothing asked")
            await until(() => pg.shown?.enabled?.length === 5, 'every action on')
            check(true, 'its project right: every action on')
            await shot('map-page-ok')
            // The game's folder gone after: the World Editor's button says so.
            fs.writeFileSync(bni, text.replace(/^\/\/ game=.*$/m, `game=${JSON.stringify(path.join(loose, 'gone'))}`))
            pg.receive({type: 'we'})
            check(pg.refused === 'Not opened in the World Editor' && pg.status.state === 'noGame', 'the game gone: Open in World Editor refused, said')
            await shot('map-page-refused')
            fs.writeFileSync(bni, text.replace(/^\/\/ game=.*$/m, `game=${JSON.stringify(game)}`))
            // Convert to Folder with no folder root: root/ made, root=root
            // right under the map, which goes (every file named).
            // Its (listfile) over it goes with it once it's empty.
            const plain = fs.readFileSync(bni, 'utf8').replace(/^root=root\n/m, '').replace(/^root=map\.w3x$/m, 'root=map.w3x\nroot="(listfile)"')
            fs.writeFileSync(bni, plain)
            fs.writeFileSync(path.join(loose, '(listfile)'), 'war3map.j\r\n')
            fs.rmSync(path.join(loose, 'root'), {recursive: true, force: true})
            const done = await vscode.commands.executeCommand('wc3.map.toFolder', vscode.Uri.file(made), {yes: true, noTrash: true})
            check(done?.folder === path.join(loose, 'root') && done.removed, `converted into root/${done?.error ? `, not: ${done.error}` : ''}`)
            const after = fs.readFileSync(bni, 'utf8').match(/^root=.*$/gm)
            check(JSON.stringify(after) === '["root=root"]', `roots: root= the folder in the map's place (${after})`)
            check(fs.existsSync(path.join(loose, 'root', 'war3map.w3i')), "the map's files in root/")
            check(!fs.existsSync(made) && !fs.existsSync(path.join(loose, '(listfile)')) && done.listfile, 'the emptied map gone with its (listfile)')
            check(done.backup && fs.existsSync(done.backup) && path.dirname(done.backup) === path.join(loose, '.backup') && /^\d{4}-\d\d-\d\d_\d\d:\d\d:\d\d_map\.w3x$/.test(path.basename(done.backup)), `the map as it was in .backup/ (${path.basename(done.backup ?? '')})`)
            // A (listfile) root right over a map: root=root goes under it.
            const two = path.join(loose, 'two')
            fs.mkdirSync(two)
            fs.copyFileSync(map, path.join(two, 'map.w3x'))
            fs.writeFileSync(path.join(two, '(listfile)'), 'war3map.j\r\n')
            fs.writeFileSync(path.join(two, 'wc3.bni'), `[project]\ngame=${JSON.stringify(game)}\n\n[map]\nroot=map.w3x\nroot="(listfile)"\n`)
            check(require(path.join(__dirname, '..', 'roots.js')).folderFor(two, path.join(two, 'map.w3x')) === path.join(two, 'root'), 'root/ made for a map with a (listfile)')
            const roots2 = fs.readFileSync(path.join(two, 'wc3.bni'), 'utf8').match(/^root=.*$/gm)
            check(JSON.stringify(roots2) === JSON.stringify(['root=map.w3x', 'root="(listfile)"', 'root=root']), `root=root under the (listfile) (${roots2})`)
            // Convert to Folder from the page: asked in its own dialog, the
            // folder's files each (Skip, for all).
            fs.writeFileSync(path.join(two, 'root', 'war3map.j'), 'mine')
            fs.writeFileSync(path.join(two, 'root', 'war3map.w3i'), 'mine')
            const twoMap = path.join(two, 'map.w3x')
            await page(twoMap)
            const tp = api.mapPages.get(twoMap)
            const converting = vscode.commands.executeCommand('wc3.map.toFolder', vscode.Uri.file(twoMap), {noTrash: true})
            await until(() => tp.asking?.dialog.title.startsWith('Convert'), 'asked to convert, in the page')
            check(tp.asking.dialog.body.some(b => b.ul?.some(li => li.includes('**2**'))), 'the dialog says the folder has 2 of its files')
            await shot('convert-dialog')
            tp.click('convert')
            await until(() => tp.asking?.dialog.title.includes('is already in'), 'asked about a file the folder has')
            check(!!tp.asking.dialog.check, 'with For the other 1')
            await shot('convert-conflict')
            tp.click('skip', true)
            const conv = await converting
            check(conv?.skipped === 2 && fs.readFileSync(path.join(two, 'root', 'war3map.j'), 'utf8') === 'mine', `both skipped, the folder's kept (${conv?.error ?? conv?.skipped})`)
            check(!tp.pageError, `the page fine${tp.pageError ? `, not: ${tp.pageError}` : ''}`)
            // A map in a project, not one of its roots.
            const other = path.join(path.dirname(map), 'other.w3x')
            fs.copyFileSync(map, other)
            await page(other)
            await state(other, 'notRoot', 'not a root: said')
            await vscode.commands.executeCommand('workbench.action.closeAllEditors')
        }},
        {name: 'project-in-folder', run: async () => {
            log('New Project on a folder: wc3.bni with root/ its root, .gitignore made')
            const game = fs.readFileSync(manifest.fsPath, 'utf8').match(/^game="?([^"\n]+)"?$/m)[1]
            const folder = path.join(path.dirname(map), 'fresh')
            fs.rmSync(folder, {recursive: true, force: true})
            fs.mkdirSync(folder)
            fs.writeFileSync(path.join(folder, '.gitignore'), 'notes.txt\nbuild/')
            check(await vscode.commands.executeCommand('wc3.project.new', {folder, game}) === folder, 'made')
            const bni = fs.readFileSync(path.join(folder, 'wc3.bni'), 'utf8')
            check(/^\[map\]\nroot=root$/m.test(bni), 'root=root')
            check(bni.includes(`game=${JSON.stringify(game)}`) || bni.includes(`game=${game}`), 'game=')
            check(fs.statSync(path.join(folder, 'root')).isDirectory(), 'root/ made')
            check(fs.readFileSync(path.join(folder, '.gitignore'), 'utf8') === 'notes.txt\nbuild/\n.DS_Store\n.wc3/\n', '.gitignore: its own lines kept, the missing added')
        }},
        {name: 'project-from-map', run: async () => {
            log('New Project from Map: the original in .backup/, map.w3x the lowest root, root/ over it')
            const game = fs.readFileSync(manifest.fsPath, 'utf8').match(/^game="?([^"\n]+)"?$/m)[1]
            const folder = path.join(path.dirname(map), 'from-map')
            fs.rmSync(folder, {recursive: true, force: true})
            fs.mkdirSync(folder)
            const original = path.join(folder, 'Last Guards.w3x')
            fs.copyFileSync(map, original)
            const size = fs.statSync(original).size
            check(await vscode.commands.executeCommand('wc3.project.fromMap', vscode.Uri.file(original), {game}) === folder, 'made')
            check(!fs.existsSync(original), 'the map moved')
            const backups = fs.readdirSync(path.join(folder, '.backup'))
            const kept = backups.find(n => /^\d{4}-\d\d-\d\d_\d\d:\d\d:\d\d_Last Guards\.w3x$/.test(n))
            check(!!kept && fs.statSync(path.join(folder, ".backup", kept)).size === size, `the original in .backup/ as YYYY-MM-DD_HH:MM:SS_Last Guards.w3x (${backups})`)
            check(fs.statSync(path.join(folder, 'map.w3x')).size === size, 'the project\'s copy map.w3x')
            check(/^\[map\]\nroot=map\.w3x\nroot=root$/m.test(fs.readFileSync(path.join(folder, 'wc3.bni'), 'utf8')), 'roots: map.w3x, then root')
            check(fs.readFileSync(path.join(folder, '.gitignore'), 'utf8') === '.DS_Store\nbuild/\n.wc3/\n.backup/\n', '.gitignore made (the map under 90 MB not in it)')
            check(await vscode.commands.executeCommand('wc3.project.fromMap', vscode.Uri.file(path.join(folder, ".backup", kept)), {game}) === null && !fs.existsSync(path.join(folder, '.backup', 'wc3.bni')), 'a backup: no project made of it')
            check(await vscode.commands.executeCommand('wc3.project.fromMap', vscode.Uri.file(path.join(folder, 'map.w3x')), {game}) === null, 'a project\'s map: not made again')
        }},
        {name: 'map-page-revived', run: async () => {
            log("A map's tab shown with no page of ours (VS Code didn't give it back after its extension host restarted): opened again")
            const uri = vscode.Uri.file(map)
            await vscode.commands.executeCommand('vscode.openWith', uri, 'wc3.map')
            const first = await until(() => api.mapPages.get(map)?.info && api.mapPages.get(map), 'the page read')
            check(first.info.files > 0, 'the page shows the map')
            // As after a restart: the tab is there, nothing of ours behind it.
            api.mapPages.delete(map)
            await vscode.commands.executeCommand('workbench.action.files.newUntitledFile')
            await vscode.commands.executeCommand('workbench.action.previousEditor')
            const again = await until(() => api.mapPages.get(map)?.info && api.mapPages.get(map), 'the page opened again', 15000)
            check(again !== first, 'a new page of ours')
            const tabs = vscode.window.tabGroups.all.flatMap(g => g.tabs).filter(t => t.input instanceof vscode.TabInputCustom && t.input.viewType === 'wc3.map')
            check(tabs.length === 1, 'one tab of the map')
            await shot('map-page-revived')
            // A page of ours: left as it is.
            await sleep(4000)
            check(api.mapPages.get(map) === again, 'a page answered is not opened again')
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
