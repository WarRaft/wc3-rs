'use strict'

/**
 * A new project, so people meet `wc3.bni` (the project: its game, its
 * map's roots, its code, its builds) by making one:
 *
 * - **New Project…**: an empty one in a folder: `wc3.bni` saying what
 *   each section is for, `map/` (the map's root: its files, which the
 *   World Editor makes when asked), `src/` (the code), `icons/` (the
 *   icons' sources); then the World Editor offered, to make the map.
 * - **New Project from Map…** (also on a `.w3x` / `.w3m` in the
 *   Explorer): `wc3.bni` beside the map, the map its root, kept as it is
 *   or made a folder (Convert Map to Folder: its files in version
 *   control).
 *
 * Both ask for the game's folder (one other projects of the workspace
 * name, another, or later) and open `wc3.bni`.
 */

const fs = require('fs')
const path = require('path')
const {window, workspace, commands, Uri} = require('vscode')

/** A value as `wc3.bni` writes it: as it is, or quoted as a JASS string. */
const value = v => /^[\w./:-]+$/.test(v) ? v : `"${v.replace(/\\/g, '\\\\').replace(/"/g, '\\"')}"`

/**
 * `wc3.bni`'s text: each section with what it's for.
 * @param {{game?: string, root?: string, code?: string, icons?: boolean}} o
 */
function manifest(o) {
    const lines = [
        '// The project: a map and the code that makes it. Its sections, each',
        '// optional (an empty file is a project too). Hover a key for its help.',
        '',
        '// The game it\'s for: its folder (Warcraft III 1.26, a Reforged install,',
        '// UjAPI ...). Its files are under the map\'s: the map can replace any.',
        '[project]',
        o.game ? `game=${value(o.game)}` : '// game="C:/Games/Warcraft III"',
        '',
        '// The map: its roots, the first lowest; a root is a folder of the map\'s',
        '// files (best: in version control) or a map. A file in a later root',
        '// replaces the same file in an earlier one.',
        '[map]',
        o.root ? `root=${value(o.root)}` : '// root=map',
        '',
        '// The code (JASS, vJASS, Zinc, cJass, Lua, AngelScript): folders and masks.',
        '[code]',
        o.code ? `sources=${value(o.code)}` : '// sources=src',
        '',
        '// A build: the map made of the roots and the code (WC3: Build Map).',
        '// Another [build] with a name= is another build: debug, release ...',
        '[build]',
        'out=build/map.w3x',
        '',
        '// Icons made from pictures (the image viewer\'s As Icon): their sources\' folder,',
        '// never built into the map; BTN, DISBTN ... made when the map names them.',
        '[icons]',
        o.icons ? 'source=icons' : '// source=icons',
        '',
        '// Test Map: how the game is run with the build.',
        '// [test]',
        '// window=1',
        '',
    ]
    return lines.join('\n')
}

/**
 * The game's folder: one another project of the workspace names, another
 * (picked), or none for now.
 * @returns {Promise<string | null | undefined>} undefined: cancelled
 */
async function askGame() {
    const known = new Set()
    for (const f of await workspace.findFiles('**/wc3.bni', '**/node_modules/**', 50)) {
        try {
            for (const m of fs.readFileSync(f.fsPath, 'utf8').matchAll(/^\s*game\s*=\s*"?([^"\n]+?)"?\s*$/gm)) {
                const g = path.resolve(path.dirname(f.fsPath), m[1])
                if (fs.existsSync(g)) known.add(g)
            }
        } catch {}
    }
    const items = [
        ...[...known].map(g => ({label: `$(folder) ${path.basename(g)}`, description: g, game: g})),
        {label: '$(folder-opened) Choose the Game\'s Folder…', description: 'Warcraft III 1.26, a Reforged install, UjAPI …', pick: true},
        {label: '$(circle-slash) Later', description: 'game= in wc3.bni, when you have it', game: null},
    ]
    const picked = await window.showQuickPick(items, {title: 'The game the project is for', placeHolder: 'Its files are under the map\'s'})
    if (!picked) return undefined
    if (!picked.pick) return picked.game
    const folder = await window.showOpenDialog({canSelectFolders: true, canSelectFiles: false, title: 'The game\'s folder', openLabel: 'This Game'})
    return folder?.[0]?.fsPath ?? undefined
}

/** `dir`'s path as `wc3.bni` in `project` writes it. */
const relative = (project, dir) => {
    const rel = path.relative(project, dir)
    return (rel && !rel.startsWith('..') && !path.isAbsolute(rel) ? rel : dir).split(path.sep).join('/')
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
     * New Project… (see the header). `given` instead of asking: the tests.
     * @param {{folder?: string, game?: string | null, map?: boolean}} [given]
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
        for (const dir of ['map', 'src', 'icons']) fs.mkdirSync(path.join(folder, dir), {recursive: true})
        fs.writeFileSync(path.join(folder, 'wc3.bni'), manifest({game: game ? relative(folder, game) : undefined, root: 'map', code: 'src', icons: true}))
        // Build output and what's made of the sources stay out of version control.
        const ignore = path.join(folder, '.gitignore')
        if (!fs.existsSync(ignore)) fs.writeFileSync(ignore, 'build/\n.wc3/\n')
        if (given.folder) return folder
        await open(folder)
        const go = await window.showInformationMessage('The project has no map yet: make one in the World Editor (its tileset, ground and size)?', 'Make the Map')
        if (go === 'Make the Map') await commands.executeCommand('wc3.editor.open', Uri.file(path.join(folder, 'wc3.bni')))
        return folder
    }

    /**
     * New Project from Map… (see the header).
     * @param {import('vscode').Uri} [uri]
     * @param {{game?: string | null, keep?: boolean}} [given]
     */
    const fromMap = async (uri, given = {}) => {
        let map = uri instanceof Uri ? uri.fsPath : undefined
        if (!map) {
            const picked = await window.showOpenDialog({canSelectMany: false, filters: {'Warcraft III map': ['w3x', 'w3m']}, title: 'The map to make a project of'})
            map = picked?.[0]?.fsPath
        }
        if (!map) return null
        const project = path.dirname(map)
        if (fs.existsSync(path.join(project, 'wc3.bni'))) {
            window.showWarningMessage(`There's a project there already (${path.join(project, 'wc3.bni')}): its wc3.bni opened; add the map as a root in [map] if it isn't one.`)
            await window.showTextDocument(Uri.file(path.join(project, 'wc3.bni')))
            return null
        }
        let keep = given.keep
        if (keep === undefined) {
            const how = await window.showQuickPick([
                {label: '$(folder) Make It a Folder', description: 'recommended', detail: 'Its files written into a folder beside it, the project\'s root: each file in version control, the map built of them', keep: false},
                {label: '$(file-zip) Keep the Map', detail: 'The map itself the root, as it is: its files edited inside it', keep: true},
            ], {title: `A project of ${path.basename(map)}`})
            if (!how) return null
            keep = how.keep
        }
        const game = 'game' in given ? given.game : await askGame()
        if (game === undefined) return null
        fs.writeFileSync(path.join(project, 'wc3.bni'), manifest({game: game ? relative(project, game) : undefined, root: path.basename(map)}))
        const ignore = path.join(project, '.gitignore')
        if (!fs.existsSync(ignore)) fs.writeFileSync(ignore, 'build/\n.wc3/\n')
        // The folder in the map's place among the roots (Convert Map to Folder does it).
        if (!keep) await commands.executeCommand('wc3.map.toFolder', Uri.file(map), 'game' in given ? {to: path.join(project, path.basename(map, path.extname(map)))} : {})
        if ('game' in given) return project
        await open(project)
        return project
    }

    context.subscriptions.push(
        commands.registerCommand('wc3.project.new', given => empty(given ?? {}).catch(e => window.showErrorMessage(`WC3: ${e.message}`))),
        commands.registerCommand('wc3.project.fromMap', (uri, given) => fromMap(uri, given ?? {}).catch(e => window.showErrorMessage(`WC3: ${e.message}`))),
    )
}

module.exports = {registerNewProject, manifest}
