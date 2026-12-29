'use strict'

/**
 * A map with no triggers file (`war3map.wtg`): a map made anew, one whose
 * triggers were taken out into the project's code, a protected one with
 * its script alone. What the trigger editor does then ({@link plan}), by
 * where the map is:
 *
 * - **in a project** (one of its roots, or inside one): the editor opens
 *   empty, with nothing asked; World Editor's two files are made when it's
 *   saved ({@link begin}), and it says so;
 * - **a map (`.w3x`) that's no project's:** a page says what's made in it,
 *   Create Triggers makes it; or a project of the map (Create Project);
 * - **a folder in no project:** as the map's own page has it: Create
 *   Project (`wc3.project.fromFolder`), then the first;
 * - **a folder in a project, not its root:** Create Triggers;
 * - **a backup** (`.backup/`): said, nothing offered: it's kept as it was;
 * - **a custom script (`war3map.wct`) with triggers' code, the triggers
 *   gone:** whose code it is can't be told, and new triggers would be given
 *   it by their places: its code opened, or the editor without it.
 */

const fs = require('fs')
const path = require('path')
const {workspace, window, commands, Range, WorkspaceEdit} = require('vscode')
const {manifestOf, settingsText} = require('./project')
const edit = require('./manifest-edit')
const {fileUri, textUri, sibling, pathOf, mapOf} = require('./uris')

const WTG = 'war3map.wtg'
const WCT = 'war3map.wct'

const exists = uri => workspace.fs.stat(uri).then(() => true, () => false)

// ---------------------------------------------------------------- the files

/**
 * The files an editor was opened on before they're there: their text, by
 * their path; the `wc3obj:` file system gives it until a file is there.
 * @type {Map<string, string>}
 */
const begun = new Map()
const key = file => file.toLowerCase()

/** The text of a file begun and not made yet; undefined: none. @param {string} file */
const textOf = file => begun.get(key(file))
/** A file is there now (or its editor is gone). @param {string} file */
const made = file => begun.delete(key(file))

/**
 * The two files with nothing in them but a category to make triggers in,
 * of the game the map is for: Reign of Chaos' map info (`war3map.w3i`,
 * before version 25) has their older kind.
 * @param {string} wtg
 */
async function texts(wtg) {
    const info = await workspace.fs.readFile(sibling(fileUri(wtg), 'war3map.w3i')).then(b => Buffer.from(b), () => null)
    // (Or kept as its text.)
    const kept = info ? null : await workspace.fs.readFile(sibling(fileUri(wtg), 'war3map.w3i.bni')).then(b => Buffer.from(b).toString('utf8'), () => null)
    const version = info && info.length >= 4 ? info.readUInt32LE(0) : Number(/^\s*version\s*=\s*(\d+)/m.exec(kept ?? '')?.[1] ?? 25)
    const roc = version < 25
    const [wtgVersion, game] = roc ? [4, 1] : [7, 2]
    return {
        [WTG]: `[wtg]\nversion=${wtgVersion}\ngame=${game}\n\n[category]\nindex=0\nname="Initialization"\n`,
        [WCT]: roc ? '// @wct version=0\n' : '// @wct version=1\n// @wct comment ""\n// @wct header\n',
    }
}

/** The files not there begun: an editor on them opens empty, saved it makes them. Their paths. @param {string} wtg */
async function begin(wtg) {
    const files = []
    for (const [name, text] of Object.entries(await texts(wtg))) {
        const file = path.join(path.dirname(wtg), name)
        if (await exists(fileUri(file))) continue
        begun.set(key(file), text)
        files.push(file)
    }
    return files
}

/** The files not there made at once. @param {string} wtg */
async function create(wtg) {
    await begin(wtg)
    // The triggers last: what waits for them has both.
    for (const name of [WCT, WTG]) await make(path.join(path.dirname(wtg), name))
}

/** A file begun made, with the text it began with. @param {string} file */
async function make(file) {
    const text = textOf(file)
    if (text !== undefined) await workspace.fs.writeFile(textUri(file), Buffer.from(text, 'utf8'))
}

// ---------------------------------------------------------------- where

/** The project's roots, lowest first. @param {string | null} manifest */
const rootsOf = manifest => (manifest ? edit.get(settingsText(manifest), 'map', 'root').map(r => path.resolve(path.dirname(manifest), edit.unvalue(r))) : [])

/**
 * The triggers file of a project's map whose terrain is in `folder`: the
 * highest root's that has one (as a build reads it), else beside the terrain.
 * @param {string} folder
 */
async function triggersOf(folder) {
    for (const root of rootsOf(manifestOf(folder)).reverse()) {
        const file = path.join(root, WTG)
        if (await exists(fileUri(file))) return file
    }
    return path.join(folder, WTG)
}

/** How many triggers' places a custom script has, and how many have code. @param {string} text */
function places(text) {
    const marks = text.match(/^[ \t]*(?:\/\/|--)[ \t]*@wct[ \t]+trigger\b.*$/gm) ?? []
    return {all: marks.length, code: marks.filter(m => !/\bnone\s*$/.test(m)).length}
}

// ---------------------------------------------------------------- what's done

/**
 * @typedef {object} Page  what's said in place of the triggers
 * @property {string} title
 * @property {string[]} text  a paragraph each
 * @property {{name: string, what: string}[]} files  what will be made
 * @property {{id: string, label: string}[]} actions
 */

/**
 * What to do about the triggers `wtg` (the path the file would be at).
 * Null: the file is there. `page`: what's said; with `empty`, in the
 * editor, open and empty; without, instead of it till `run` (one of its
 * actions) gives where the triggers are now (`wtg` or, the map moved into
 * a project, another path), or null: nothing changed.
 *
 * @param {string} wtg
 * @returns {Promise<{page: Page, empty: boolean, run: (id: string) => Promise<string | null>} | null>}
 */
async function plan(wtg) {
    const file = fileUri(wtg)
    if (await exists(file)) return null
    const map = mapOf(wtg)
    const folder = path.dirname(wtg)
    const manifest = manifestOf(map ?? folder)
    const ours = rootsOf(manifest).some(r => key(wtg).startsWith(key(r) + path.sep))
    const where = map ? path.basename(map) : `${path.basename(folder)}/`
    const script = sibling(textUri(wtg), WCT)
    const hasScript = await exists(sibling(file, WCT))
    const files = [
        {name: WTG, what: 'the triggers: their names, events, conditions and actions, their categories and variables'},
        ...(hasScript ? [] : [{name: WCT, what: 'the map\'s custom script, and the code of triggers of custom text'}]),
    ]
    const make = {id: 'create', label: 'Create Triggers'}
    const project = {id: 'project', label: 'Create Project'}
    const run = {
        create: async () => {
            await create(wtg)
            return wtg
        },
        project: async () => {
            if (!map) return await commands.executeCommand('wc3.project.fromFolder', fileUri(folder)) ? wtg : null
            const at = await commands.executeCommand('wc3.project.fromMap', fileUri(map))
            // The project's copy of the map has a name of its own.
            const kept = fs.existsSync(map) ? map : path.join(at ?? '', `map${path.extname(map).toLowerCase()}`)
            return at ? path.join(kept, path.relative(map, wtg)) : null
        },
        script: async () => {
            await window.showTextDocument(script, {preview: false})
            return null
        },
        without: async () => {
            const doc = await workspace.openTextDocument(script)
            const from = doc.getText().search(/^[ \t]*(?:\/\/|--)[ \t]*@wct[ \t]+trigger\b/m)
            const change = new WorkspaceEdit()
            if (from >= 0) change.delete(script, new Range(doc.positionAt(from), doc.positionAt(doc.getText().length)))
            await workspace.applyEdit(change)
            return wtg
        },
    }
    const answer = (page, empty = false) => ({page: {text: [], files: [], actions: [], ...page}, empty, run: id => run[id]()})

    if (map && path.dirname(map).split(path.sep).includes('.backup')) {
        return answer({title: 'This map has no triggers', text: [`${where} is a backup, kept as the map was: nothing is made in it. The project's map is the one to make triggers in.`]})
    }
    if (!map && !manifest) {
        return answer({
            title: 'This folder is in no project',
            text: [`Triggers are worked on in a project: it says which game's triggers, natives and objects there are. One is made beside the folder, with ${where} as the map's files; the folder itself stays as it is, and a copy of it is kept.`],
            files: [
                {name: 'wc3.bni', what: `the project, in ${path.dirname(folder)}: the game, the map's roots, its code and builds`},
                {name: '.backup/', what: 'the folder as it is now'},
                {name: '.gitignore', what: 'what stays out of version control (or the lines it lacks)'},
            ],
            actions: [project],
        })
    }
    const left = hasScript ? await workspace.openTextDocument(script).then(d => places(d.getText()), () => null) : null
    // Places with no code in them: nothing to ask about, they go.
    if (left?.all && !left.code) await run.without()
    else if (left?.all) {
        return answer({
            title: 'The triggers are gone, their code is not',
            text: [
                `${where} has no ${WTG}, but its ${WCT} has places for ${left.all} trigger${left.all === 1 ? '' : 's'}, ${left.code} with code. Which trigger each was is written only in ${WTG}, and new triggers would be given this code by their places.`,
                'Starting without it takes the triggers\' code out of the custom script (the map\'s own script stays), not saved until you save: Undo in its text brings it back.',
            ],
            actions: [{id: 'script', label: `Open ${WCT}`}, {id: 'without', label: 'Start Without It'}],
        })
    }
    // What a build does once there are triggers.
    let own = null
    for (const name of ['war3map.j', 'Scripts/war3map.j', 'war3map.lua']) if (!own && await exists(sibling(file, name))) own = name
    const replaced = own ? [`The map has a script, ${own}, with no triggers it's made from. With triggers, a build makes the map's script anew of them and the project's code: what ${own} does now won't be in it unless it's moved there first.`] : []
    if (ours) {
        return answer({
            title: 'No triggers yet',
            text: [`Saving the first one makes in ${where}:`, ...replaced],
            files,
            actions: [{id: 'new', label: 'New Trigger'}],
        }, true)
    }
    return answer({
        title: 'This map has no triggers',
        text: [`Create Triggers makes in ${where}, with one empty category in them:`, ...replaced],
        files,
        actions: manifest || !map ? [make] : [make, project],
    })
}

module.exports = {plan, begin, make, made, textOf, triggersOf}
