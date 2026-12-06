'use strict'

/**
 * A new project, so people meet `wc3.bni` (the project: its game, its
 * map's roots, its code, its builds) by making one, from a folder or
 * from a map (both on the Explorer's right click):
 *
 * - **New Project…** (a folder): `wc3.bni` saying what each section is
 *   for, `root/` its root (the map's files, which the World Editor makes
 *   when asked); then the World Editor offered, to make the map.
 * - **New Project from Map…** (a `.w3x` / `.w3m`): the project in its
 *   folder; the map kept as it was in `.backup/`, the project's own copy
 *   `map.w3x` (`map.w3m`) the lowest root, `root/` over it (the
 *   map's files taken out go there: Convert Map to Folder).
 *
 * Both: `.gitignore` made or the lines it lacks added (`.DS_Store`,
 * `build/`, `.wc3/`; `.backup/`, and `map.w3x` itself over 90 MB:
 * GitHub's limit); the game's folder asked (one remembered between runs,
 * one another project of the workspace names, another checked to be one,
 * or later); `wc3.bni` opened.
 */

const fs = require('fs')
const path = require('path')
const {window, workspace, commands, Uri} = require('vscode')
const edit = require('./manifest-edit')

/** A value as `wc3.bni` writes it: as it is, or quoted as a JASS string. */
const value = v => /^[\w./:-]+$/.test(v) ? v : `"${v.replace(/\\/g, '\\\\').replace(/"/g, '\\"')}"`

/**
 * `wc3.bni`'s text: each section with what it's for (`wc3.bni.template`,
 * the MCP server's `project_new` writes the same), a value left out a
 * comment showing one.
 * @param {{game?: string, roots?: string[], code?: string, icons?: boolean}} o
 */
function manifest(o) {
    const template = fs.readFileSync(path.join(__dirname, 'wc3.bni.template'), 'utf8')
    return template
        .replace('{game}', o.game ? `game=${value(o.game)}` : '// game="C:/Games/Warcraft III"')
        .replace('{root}', o.roots?.length ? o.roots.map(r => `root=${value(r)}`).join('\n') : '// root=root')
        .replace('{code}', o.code ? `sources=${value(o.code)}` : '// sources=src')
        .replace('{icons}', o.icons ? 'source=icons' : '// source=icons')
}

/** Is `dir` a game's folder: a Warcraft III install (its archives) or a Reforged one (CASC storage)? */
function isGame(dir) {
    try {
        const names = new Set(fs.readdirSync(dir).map(n => n.toLowerCase()))
        return ['war3.mpq', 'war3x.mpq', 'war3patch.mpq', '.build.info'].some(n => names.has(n))
    } catch {
        return false
    }
}

/** The games remembered between runs (each one a project was made with), still there. */
const GAMES = 'wc3.games'
const remembered = context => (context.globalState.get(GAMES) ?? []).filter(isGame)
const remember = (context, game) => context.globalState.update(GAMES, [game, ...remembered(context).filter(g => g !== game)].slice(0, 20))

/**
 * The game's folder: one remembered or another project of the workspace
 * names, another (picked, and checked that it is one), or none for now.
 * @returns {Promise<string | null | undefined>} undefined: cancelled
 */
async function askGame(context) {
    const known = new Set(remembered(context))
    for (const f of await workspace.findFiles('**/wc3.bni', '**/node_modules/**', 50)) {
        try {
            for (const m of fs.readFileSync(f.fsPath, 'utf8').matchAll(/^\s*game\s*=\s*"?([^"\n]+?)"?\s*$/gm)) {
                const g = path.resolve(path.dirname(f.fsPath), m[1])
                if (isGame(g)) known.add(g)
            }
        } catch {}
    }
    const items = [
        ...[...known].map(g => ({label: `$(folder) ${path.basename(g)}`, description: g, game: g})),
        {label: '$(folder-opened) Choose the Game\'s Folder…', description: 'Warcraft III 1.26, a Reforged install, UjAPI …', pick: true},
        {label: '$(circle-slash) Later', description: 'game= in wc3.bni, when you have it', game: null},
    ]
    for (;;) {
        const picked = await window.showQuickPick(items, {title: 'The game the project is for', placeHolder: 'Its files are under the map\'s'})
        if (!picked) return undefined
        if (!picked.pick) {
            if (picked.game) await remember(context, picked.game)
            return picked.game
        }
        const folder = (await window.showOpenDialog({canSelectFolders: true, canSelectFiles: false, title: 'The game\'s folder', openLabel: 'This Game'}))?.[0]?.fsPath
        if (!folder) continue
        if (isGame(folder)) {
            await remember(context, folder)
            return folder
        }
        window.showWarningMessage(`${folder} isn't a game's folder: no War3.mpq, War3x.mpq, War3Patch.mpq (Warcraft III) nor .build.info (Reforged) in it.`)
    }
}

/** The folders and files of ours that stay out of version control. */
const IGNORED = ['.DS_Store', 'build/', '.wc3/']

/**
 * `.gitignore` made, or the lines it lacks added to it (one it has, by
 * its text, left as it is).
 */
function ignore(project, lines) {
    const file = path.join(project, '.gitignore')
    const was = fs.existsSync(file) ? fs.readFileSync(file, 'utf8') : ''
    const has = new Set(was.split(/\r?\n/).map(l => l.trim()))
    const add = lines.filter(l => !has.has(l))
    if (!add.length && fs.existsSync(file)) return
    fs.writeFileSync(file, was + (was && !was.endsWith('\n') ? '\n' : '') + add.map(l => l + '\n').join(''))
}

/** A map this big (90 MB: GitHub refuses files over 100 MB) stays out of version control. */
const BIG = 90 * 1024 * 1024

/** `dir`'s path as `wc3.bni` in `project` writes it. */
const relative = (project, dir) => {
    const rel = path.relative(project, dir)
    return (rel && !rel.startsWith('..') && !path.isAbsolute(rel) ? rel : dir).split(path.sep).join('/')
}

/** The project's folder root: the map's files (the World Editor's, a map's taken out). */
const ROOT = 'root'
/** Where a map a project was made of is kept as it was. */
const BACKUP = '.backup'

/**
 * A copy of `map` in the project's `.backup/`, named by when it was made:
 * `YYYY-MM-DD_HH:MM:SS_<its name>` (local time; on Windows, which takes no
 * `:` in a name, `HH-MM-SS`), ` (2)` ... when the second is taken;
 * `.backup/` in its `.gitignore` (`ignored`). The copy's path.
 */
function backUp(project, map, ignored = true) {
    const backups = path.join(project, BACKUP)
    fs.mkdirSync(backups, {recursive: true})
    const d = new Date()
    const two = n => String(n).padStart(2, '0')
    const sep = process.platform === 'win32' ? '-' : ':'
    const stamp = `${d.getFullYear()}-${two(d.getMonth() + 1)}-${two(d.getDate())}_${two(d.getHours())}${sep}${two(d.getMinutes())}${sep}${two(d.getSeconds())}`
    const name = path.basename(map)
    let backup = path.join(backups, `${stamp}_${name}`)
    for (let n = 2; fs.existsSync(backup); n++) backup = path.join(backups, `${stamp}_${path.basename(name, path.extname(name))} (${n})${path.extname(name)}`)
    fs.copyFileSync(map, backup)
    if (ignored) ignore(project, [`${BACKUP}/`])
    return backup
}

/** The nearest `wc3.bni` at `dir` or above it. */
function manifestAbove(dir) {
    for (;;) {
        const f = path.join(dir, 'wc3.bni')
        if (fs.existsSync(f)) return f
        if (path.dirname(dir) === dir) return null
        dir = path.dirname(dir)
    }
}

/**
 * What a map has to be worked on (the World Editor, builds, checks: all
 * need a project and its game): `state` none (no project), `noGame` (its
 * `game=` missing, or no game's folder), `notRoot` (a project of other
 * roots: it isn't one), or `ok`; `manifest` the project's.
 */
function mapStatus(map) {
    const manifest = manifestAbove(path.dirname(map))
    if (!manifest) return {state: 'none', manifest: null}
    const project = path.dirname(manifest)
    const text = fs.readFileSync(manifest, 'utf8')
    const games = edit.get(text, 'project', 'game').map(edit.unvalue).filter(Boolean).map(g => path.resolve(project, g))
    const roots = edit.get(text, 'map', 'root').map(edit.unvalue).map(r => path.resolve(project, r).toLowerCase())
    if (!roots.includes(path.resolve(map).toLowerCase())) return {state: 'notRoot', manifest}
    // The roots as the project reads them: each there, none in another.
    for (const [i, r] of roots.entries()) {
        if (!fs.existsSync(r)) return {state: 'badRoot', manifest, root: path.relative(project, r) || '.', problem: "doesn't exist"}
        const within = roots.slice(0, i).find(o => o === r || (r + path.sep).startsWith(o + path.sep) || (o + path.sep).startsWith(r + path.sep))
        if (within) return {state: 'badRoot', manifest, root: path.relative(project, r) || '.', problem: within === r ? 'is given twice' : `overlaps ${path.relative(project, within) || '.'}: roots can't hold one another`}
    }
    if (!games.some(isGame)) return {state: 'noGame', manifest, game: games[0] ?? null}
    return {state: 'ok', manifest}
}

/** `wc3.bni` opened, its folder in the workspace offered when it isn't. */
async function open(project) {
    const file = Uri.file(path.join(project, 'wc3.bni'))
    await window.showTextDocument(file)
    const inside = (workspace.workspaceFolders ?? []).some(f => f.uri.scheme === 'file' && (project + path.sep).startsWith(f.uri.fsPath + path.sep))
    if (!inside) {
        const choice = await window.showInformationMessage(`The project is in ${project}, not in this window's folders.`, 'Add to Workspace', 'Open Folder')
        if (choice === 'Add to Workspace') workspace.updateWorkspaceFolders(workspace.workspaceFolders?.length ?? 0, 0, {uri: Uri.file(project)})
        else if (choice === 'Open Folder') await commands.executeCommand('vscode.openFolder', Uri.file(project))
    }
}

/**
 * @param {import('vscode').ExtensionContext} context
 */
function registerNewProject(context) {
    /**
     * New Project… (see the header): in `given.folder`, the folder
     * right-clicked, or one picked. `given.game` instead of asking: the tests.
     * @param {{folder?: string, game?: string | null}} [given]
     */
    const empty = async (given = {}) => {
        let folder = given.folder
        if (!folder) {
            const picked = await window.showOpenDialog({canSelectFolders: true, canSelectFiles: false, canSelectMany: false, title: 'The new project\'s folder (an empty one, or make one in the dialog)', openLabel: 'Make the Project Here'})
            folder = picked?.[0]?.fsPath
        }
        if (!folder) return null
        if (fs.existsSync(path.join(folder, 'wc3.bni'))) {
            window.showWarningMessage(`${folder} is a project already: its wc3.bni opened.`)
            await window.showTextDocument(Uri.file(path.join(folder, 'wc3.bni')))
            return null
        }
        const game = 'game' in given ? given.game : await askGame(context)
        if (game === undefined) return null
        fs.mkdirSync(path.join(folder, ROOT), {recursive: true})
        fs.writeFileSync(path.join(folder, 'wc3.bni'), manifest({game: game ? relative(folder, game) : undefined, roots: [ROOT]}))
        ignore(folder, IGNORED)
        if ('game' in given) return folder
        await open(folder)
        const go = await window.showInformationMessage('The project has no map yet: make one in the World Editor (its tileset, ground and size)?', 'Make the Map')
        if (go === 'Make the Map') await commands.executeCommand('wc3.editor.open', Uri.file(path.join(folder, 'wc3.bni')))
        return folder
    }

    /**
     * New Project from Map… (see the header): the project in the map's
     * folder.
     * @param {import('vscode').Uri} [uri]
     * @param {{game?: string | null}} [given]
     */
    const fromMap = async (uri, given = {}) => {
        let map = uri instanceof Uri ? uri.fsPath : undefined
        if (!map) {
            const picked = await window.showOpenDialog({canSelectMany: false, filters: {'Warcraft III map': ['w3x', 'w3m']}, title: 'The map to make a project of'})
            map = picked?.[0]?.fsPath
        }
        if (!map) return null
        const project = path.dirname(map)
        if (path.basename(project) === BACKUP) {
            window.showWarningMessage(`${path.basename(map)} is a backup a project keeps as the map was; the project is ${path.dirname(project)}.`)
            return null
        }
        if (fs.existsSync(path.join(project, 'wc3.bni'))) {
            window.showWarningMessage(`There's a project there already (${path.join(project, 'wc3.bni')}): its wc3.bni opened; add the map as a root in [map] if it isn't one.`)
            await window.showTextDocument(Uri.file(path.join(project, 'wc3.bni')))
            return null
        }
        const base = `map${path.extname(map).toLowerCase()}`
        const same = path.basename(map).toLowerCase() === base
        if (!same && fs.existsSync(path.join(project, base))) {
            window.showWarningMessage(`${path.join(project, base)} is there already: the project's map would be it. Move it away first.`)
            return null
        }
        const game = 'game' in given ? given.game : await askGame(context)
        if (game === undefined) return null
        // The original kept as it was, out of version control; the
        // project's own copy the lowest root.
        const backup = backUp(project, map, false)
        if (!same) fs.renameSync(map, path.join(project, base))
        fs.mkdirSync(path.join(project, ROOT), {recursive: true})
        fs.writeFileSync(path.join(project, 'wc3.bni'), manifest({game: game ? relative(project, game) : undefined, roots: [base, ROOT]}))
        ignore(project, [...IGNORED, `${BACKUP}/`, ...(fs.statSync(backup).size > BIG ? [`/${base}`] : [])])
        if ('game' in given) return project
        await open(project)
        return project
    }

    /**
     * The project's game: asked (one remembered ..., or a folder checked to
     * be one) and written as its `[project] game=`. Whether one was.
     * @param {import('vscode').Uri | string} target its wc3.bni, or a file in it
     */
    const setGame = async target => {
        const at = target instanceof Uri ? target.fsPath : target
        const manifest = at && (path.basename(at) === 'wc3.bni' ? at : manifestAbove(path.dirname(at)))
        if (!manifest) return false
        const game = await askGame(context)
        if (!game) return false
        const project = path.dirname(manifest)
        const open = workspace.textDocuments.find(d => d.uri.fsPath === manifest)
        if (open?.isDirty) await open.save()
        fs.writeFileSync(manifest, edit.set(fs.readFileSync(manifest, 'utf8'), 'project', 'game', [edit.value(relative(project, game))]))
        window.showInformationMessage(`WC3: the project's game is ${game}.`)
        return true
    }

    context.subscriptions.push(
        commands.registerCommand('wc3.project.setGame', target => setGame(target).catch(e => window.showErrorMessage(`WC3: ${e.message}`))),
        // From the Explorer: the folder right-clicked.
        commands.registerCommand('wc3.project.new', given => empty(given instanceof Uri ? {folder: given.fsPath} : given ?? {}).catch(e => window.showErrorMessage(`WC3: ${e.message}`))),
        commands.registerCommand('wc3.project.fromMap', (uri, given) => fromMap(uri, given ?? {}).catch(e => window.showErrorMessage(`WC3: ${e.message}`))),
    )
}

module.exports = {registerNewProject, manifest, mapStatus, isGame, backUp}
