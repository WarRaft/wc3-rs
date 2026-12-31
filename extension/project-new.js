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
 *   map's files taken out go there: Convert Map to Folder); or, asked,
 *   the map kept as the `.w3x` it is, under its own name, the one root,
 *   the code in `src/` (MCP's `project_new` `keep`).
 *
 * - **Create Project** of a map kept as a folder (`wc3.project.fromFolder`,
 *   offered where a thing needs a project): beside the folder, its root.
 *
 * All: `.mcp.json` naming `wc3 mcp` (`wc3 install <project>`: the
 * binary where no update moves it, `~/.wc3/bin/wc3`), so an AI agent in
 * the project sees the MCP server; `.gitignore` made or the lines it lacks added (`.DS_Store`,
 * `build/`, `.wc3/`, `wc3.local.bni`; `.backup/`, and `map.w3x` itself over 90 MB:
 * GitHub's limit); the game's folder asked (one remembered between runs,
 * one another project of the workspace names, another checked to be one,
 * or later); `wc3.bni` opened.
 */

const fs = require('fs')
const path = require('path')
const {window, workspace, commands, Uri} = require('vscode')
const edit = require('./manifest-edit')
const {LOCAL, LOCAL_HEAD, manifestOf, relative, settingsText, writeSettings, ignore} = require('./project')
const {isGame, projectGame} = require('./game-folder')
const {pathOf} = require('./uris')
const {execFile} = require('child_process')

/**
 * `project`'s `.mcp.json` made to name `wc3 mcp` (`wc3 install <project>`,
 * which copies the binary to `~/.wc3/bin` too); what failed said, never
 * stopping the project.
 * @param {string | null} binary
 * @param {string} project
 */
function connect(binary, project) {
    if (!binary) return Promise.resolve(null)
    return new Promise(resolve => execFile(binary, ['install', project], {timeout: 60000}, (err, out) => {
        if (err) {
            window.showWarningMessage(`WC3: .mcp.json (AI agents' MCP server) not written: ${err.message}`)
            return resolve(null)
        }
        try { resolve(JSON.parse(out).projects[project]) } catch { resolve(null) }
    }))
}

/**
 * `wc3.bni`'s text: each section with what it's for (`wc3.bni.template`,
 * the MCP server's `project_new` writes the same), a value left out a
 * comment showing one.
 * `angelscript`: the map's script is its author's AngelScript, for UjAPI.
 * @param {{game?: string, roots?: string[], code?: string, out?: string, icons?: boolean, angelscript?: boolean}} o
 */
function manifest(o) {
    const template = fs.readFileSync(path.join(__dirname, 'wc3.bni.template'), 'utf8')
    return template
        .replace('{game}', o.game ? `game=${edit.value(o.game)}` : '// game="C:/Games/Warcraft III"')
        .replace('{root}', o.roots?.length ? o.roots.map(r => `root=${edit.value(r)}`).join('\n') : '// root=root')
        .replace('{code}', o.code ? `sources=${edit.value(o.code)}` : '// sources=src')
        .replace('{out}', edit.value(`build/${o.out ?? 'map.w3x'}`))
        .replace('{script}', o.angelscript ? "// AngelScript: a war3map.as in a root is kept as it is; one in [code]\n// sources= is one script with what the build makes (gg_unit_ ... seen in it).\nscript=as\n" : '')
        .replace('{test}', o.angelscript ? "// The map's script is AngelScript, made for UjAPI: run with it (ujapi=0: by\n// wc3-run itself, with its natives in place of UjAPI's).\n[test]\nujapi=1" : '// [test]')
        .replace('{icons}', o.icons ? 'source=icons' : '// source=icons')
}

/**
 * A new project's settings written: `wc3.bni`, and the game's folder,
 * this person's own, in `wc3.local.bni` (in the project's folder: in
 * `wc3.bni`, for everyone).
 * @param {string} project @param {string | null} game @param {{roots: string[], code?: string, out?: string, angelscript?: boolean}} o
 */
function settings(project, game, o) {
    const at = game ? relative(project, game) : undefined
    const own = at !== undefined && path.isAbsolute(at)
    fs.writeFileSync(path.join(project, 'wc3.bni'), manifest({...o, game: own ? undefined : at}))
    if (own) fs.writeFileSync(path.join(project, LOCAL), edit.set(LOCAL_HEAD, 'project', 'game', [edit.value(at)]))
}

/** Is the script of `map` (a file or a folder) its author's AngelScript? @param {string | null} binary @param {string} map @returns {Promise<boolean>} */
function isAngelScript(binary, map) {
    if (!binary) return Promise.resolve(false)
    return new Promise(resolve => execFile(binary, ['angelscript', map], {timeout: 60000}, (err, out) => resolve(!err && out.trim() !== 'null')))
}

/** The folders and files of ours that stay out of version control. */
const IGNORED = ['.DS_Store', 'build/', '.wc3/', LOCAL]

/** A map this big (90 MB: GitHub refuses files over 100 MB) stays out of version control. */
const BIG = 90 * 1024 * 1024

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
    // One the same there already (a new project's, a minute ago): it's enough.
    const size = fs.statSync(map).isFile() ? fs.statSync(map).size : -1
    for (const n of fs.readdirSync(backups)) {
        const there = path.join(backups, n)
        const s = fs.statSync(there)
        if (s.isFile() && s.size === size && fs.readFileSync(there).equals(fs.readFileSync(map))) return there
    }
    const d = new Date()
    const two = n => String(n).padStart(2, '0')
    const sep = process.platform === 'win32' ? '-' : ':'
    const stamp = `${d.getFullYear()}-${two(d.getMonth() + 1)}-${two(d.getDate())}_${two(d.getHours())}${sep}${two(d.getMinutes())}${sep}${two(d.getSeconds())}`
    const name = path.basename(map)
    let backup = path.join(backups, `${stamp}_${name}`)
    for (let n = 2; fs.existsSync(backup); n++) backup = path.join(backups, `${stamp}_${path.basename(name, path.extname(name))} (${n})${path.extname(name)}`)
    fs.cpSync(map, backup, {recursive: true})
    if (ignored) ignore(project, [`${BACKUP}/`])
    return backup
}

/**
 * What a map has to be worked on (the World Editor, builds, checks: all
 * need a project and its game): `state` none (no project), `noGame` (its
 * `game=` missing, or no game's folder), `notRoot` (a project of other
 * roots: it isn't one), or `ok`; `manifest` the project's.
 */
function mapStatus(map) {
    const manifest = manifestOf(path.dirname(map))
    if (!manifest) return {state: 'none', manifest: null}
    const project = path.dirname(manifest)
    const text = settingsText(manifest)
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
    const inside = (workspace.workspaceFolders ?? []).some(f => f.uri.scheme === 'file' && (project + path.sep).startsWith(pathOf(f.uri) + path.sep))
    if (!inside) {
        const choice = await window.showInformationMessage(`The project is in ${project}, not in this window's folders.`, 'Add to Workspace', 'Open Folder')
        if (choice === 'Add to Workspace') workspace.updateWorkspaceFolders(workspace.workspaceFolders?.length ?? 0, 0, {uri: Uri.file(project)})
        else if (choice === 'Open Folder') await commands.executeCommand('vscode.openFolder', Uri.file(project))
    }
}

/**
 * @param {import('vscode').ExtensionContext} context
 */
/**
 * @param {import('vscode').ExtensionContext} context
 * @param {import('./game-folder').Games} games
 * @param {string | null} [binary] `wc3`, for `.mcp.json` (`connect`)
 */
function registerNewProject(context, games, binary = null) {
    const askGame = () => games.pick({title: 'The game the project is for', later: true})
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
        const game = 'game' in given ? given.game : await askGame()
        if (game === undefined) return null
        fs.mkdirSync(path.join(folder, ROOT), {recursive: true})
        settings(folder, game, {roots: [ROOT]})
        ignore(folder, IGNORED)
        await connect(binary, folder)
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
     * @param {{game?: string | null, keep?: boolean}} [given] `keep` instead of asking: the tests, a page that made its choice
     */
    const fromMap = async (uri, given = {}) => {
        let map = uri instanceof Uri ? pathOf(uri) : undefined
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
        const picked = 'keep' in given || 'game' in given ? given : await window.showQuickPick([
            {label: 'Files in a Folder', detail: 'The map is renamed map' + path.extname(map).toLowerCase() + ', its files can be taken out into root/: for version control and work on it together.', keep: false},
            {label: 'Keep the Map as It Is', detail: `${path.basename(map)} stays what the World Editor edits; the code goes in src/, a build puts them together.`, keep: true},
        ], {title: `A project of ${path.basename(map)}: how is its map kept?`})
        if (!picked) return null
        const keep = !!picked.keep
        const base = keep ? path.basename(map) : `map${path.extname(map).toLowerCase()}`
        const same = keep || path.basename(map).toLowerCase() === base
        if (!same && fs.existsSync(path.join(project, base))) {
            window.showWarningMessage(`${path.join(project, base)} is there already: the project's map would be it. Move it away first.`)
            return null
        }
        const game = 'game' in given ? given.game : await askGame()
        if (game === undefined) return null
        // The original kept as it was, out of version control; the
        // project's own copy the lowest root.
        const backup = backUp(project, map, false)
        if (!same) fs.renameSync(map, path.join(project, base))
        fs.mkdirSync(path.join(project, keep ? 'src' : ROOT), {recursive: true})
        settings(project, game, {...(keep ? {roots: [base], code: 'src', out: base} : {roots: [base, ROOT]}), angelscript: await isAngelScript(binary, path.join(project, base))})
        ignore(project, [...IGNORED, `${BACKUP}/`, ...(fs.statSync(backup).size > BIG ? [`/${base}`] : [])])
        await connect(binary, project)
        if ('game' in given) return project
        await open(project)
        return project
    }

    /**
     * A project of a map kept as a folder (its files as they are, no map
     * around them): made beside the folder, which is its root and stays
     * where it is; a copy of it in `.backup/`, as of a map's.
     * @param {import('vscode').Uri} uri
     * @param {{game?: string | null}} [given]
     */
    const fromFolder = async (uri, given = {}) => {
        const folder = pathOf(uri)
        const there = manifestOf(folder)
        if (there) {
            window.showWarningMessage(`${folder} is in a project already: its wc3.bni opened; add the folder as a root in [map] if it isn't one.`)
            await window.showTextDocument(Uri.file(there))
            return null
        }
        const project = path.dirname(folder)
        const game = 'game' in given ? given.game : await askGame()
        if (game === undefined) return null
        backUp(project, folder, false)
        settings(project, game, {roots: [path.basename(folder)], angelscript: await isAngelScript(binary, folder)})
        ignore(project, [...IGNORED, `${BACKUP}/`])
        await connect(binary, project)
        if (!('game' in given)) await open(project)
        return project
    }

    /**
     * The project's game: asked (one remembered ..., or a folder checked to
     * be one) and written as its `[project] game=`. Whether one was.
     * @param {import('vscode').Uri | string} target its wc3.bni, or a file in it
     */
    const setGame = async target => {
        const at = target instanceof Uri ? pathOf(target) : target
        const manifest = at && manifestOf(at)
        if (!manifest) return false
        const game = await games.pick({title: 'The project\'s game'})
        if (!game) return false
        const {file, text} = projectGame(manifest, game)
        await writeSettings(file, text)
        window.showInformationMessage(`WC3: the project's game is ${game} (in ${path.basename(file)}).`)
        return true
    }

    /**
     * `.mcp.json` for AI agents in each project of the workspace (a
     * `wc3.bni` at a folder's top), or in the one of `target`: what each
     * got said. The tests pass the project.
     * @param {import('vscode').Uri | string} [target]
     */
    const mcp = async target => {
        const at = target instanceof Uri ? pathOf(target) : target
        const manifests = at ? [manifestOf(at)].filter(Boolean) : (workspace.workspaceFolders ?? []).map(f => path.join(pathOf(f.uri), 'wc3.bni')).filter(f => fs.existsSync(f))
        if (!manifests.length) {
            window.showWarningMessage('WC3: no project (wc3.bni) to write .mcp.json for.')
            return {}
        }
        const said = {}
        for (const m of manifests) said[path.dirname(m)] = await connect(binary, path.dirname(m))
        window.showInformationMessage(`WC3: .mcp.json: ${Object.entries(said).map(([p, s]) => `${path.basename(p)} ${s ?? 'failed'}`).join(', ')}. AI agents started in the project now see the WC3 MCP server.`)
        return said
    }

    context.subscriptions.push(
        commands.registerCommand('wc3.project.mcp', target => mcp(target).catch(e => window.showErrorMessage(`WC3: ${e.message}`))),
        commands.registerCommand('wc3.project.setGame', target => setGame(target).catch(e => window.showErrorMessage(`WC3: ${e.message}`))),
        // From the Explorer: the folder right-clicked.
        commands.registerCommand('wc3.project.new', given => empty(given instanceof Uri ? {folder: pathOf(given)} : given ?? {}).catch(e => window.showErrorMessage(`WC3: ${e.message}`))),
        commands.registerCommand('wc3.project.fromFolder', (uri, given) => fromFolder(uri, given ?? {}).catch(e => window.showErrorMessage(`WC3: ${e.message}`))),
        commands.registerCommand('wc3.project.fromMap', (uri, given) => fromMap(uri, given ?? {}).catch(e => window.showErrorMessage(`WC3: ${e.message}`))),
    )
}

module.exports = {registerNewProject, manifest, mapStatus, backUp, connect}
