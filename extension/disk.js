'use strict'

/**
 * What changes on disk, for the whole extension: the one place that
 * watches files. VS Code's events are gathered for a moment, each path
 * looked at once (a save that deletes the file and makes it again is a
 * change; one event many times over is one), and then one sequence is run
 * for them all: the steps in `STEPS`, each its listeners in the order they
 * came. A listener says which steps it's of, never watches itself.
 *
 * The language server and the World Editor are processes of their own,
 * each with its own watcher and its one way in (`disk_changed`).
 */

const fs = require('fs')
const path = require('path')
const {workspace, Disposable, RelativePattern, Uri} = require('vscode')
const {pathOf} = require('./uris')

/**
 * The sequence: the texts made of files (`wc3obj:`, a custom script's
 * pieces), maps opened as folders, the lists of maps and projects, then
 * what's drawn of files (it reads what the steps before brought up).
 */
const STEPS = ['texts', 'maps', 'lists', 'views']

/** How long events are gathered (ms). */
const GATHER = 150
/** Never asked about: VS Code's own are left out of its watcher already. */
const IGNORED = /[\\/](\.git|node_modules)([\\/]|$)/

/**
 * @typedef {{path: string, kind: 'created' | 'changed' | 'deleted', folder: boolean}} Change
 *   `created`: also a file put in another's place (a save that writes beside
 *   and renames: the system's word for both is one).
 *   `folder`: a folder made; one deleted isn't known for one (it isn't
 *   there to ask), so a deleted path may be a file's folder: `touches`.
 */

const same = (a, b) => a.toLowerCase() === b.toLowerCase()

/** Is the change of `file` itself, or of a folder (a map) it's in? @param {Change} change @param {string} file */
function touches(change, file) {
    return same(change.path, file) || file.toLowerCase().startsWith(change.path.toLowerCase() + path.sep)
}

/** @type {Map<string, Set<(changes: Change[]) => void>>} */
const listeners = new Map(STEPS.map(s => [s, new Set()]))
/** Files followed outside the workspace: their folder → how many, its watcher. @type {Map<string, {count: number, watcher: import('vscode').FileSystemWatcher | null}>} */
const followed = new Map()
/** What was told last of a path: its state then. An event about the same
 * state (the system's second word of one write, the watcher's after
 * `there`) isn't told again. @type {Map<string, string>} */
const told = new Map()
/** The most of them kept; the oldest go. */
const TOLD = 20000
/** Events waiting: path → whether any was of its making. @type {Map<string, boolean>} */
let waiting = new Map()
let timer = null
/** The last sequences run, for the tests. @type {Change[][]} */
const ran = []
let watchers = 0

/** The state of a path on disk: `''` when it isn't there. */
async function stateOf(file) {
    try {
        const s = await fs.promises.stat(file)
        return {state: `${s.mtimeMs}:${s.size}`, folder: s.isDirectory()}
    } catch {
        return {state: '', folder: false}
    }
}

/** @param {string} key @param {string} state */
function tell(key, state) {
    told.delete(key)
    told.set(key, state)
    if (told.size > TOLD) told.delete(told.keys().next().value)
}

/** The one sequence. @param {Change[]} changes */
function run(changes) {
    if (!changes.length) return
    ran.push(changes)
    if (ran.length > 50) ran.shift()
    for (const step of STEPS) {
        for (const listener of [...listeners.get(step)]) {
            try {
                listener(changes)
            } catch (e) {
                console.error(`WC3: files changed, ${step}:`, e)
            }
        }
    }
}

async function flush() {
    const batch = waiting
    waiting = new Map()
    const found = await Promise.all([...batch].map(async ([file, made]) => ({file, made, ...await stateOf(file)})))
    const changes = []
    for (const {file, made, state, folder} of found) {
        const key = file.toLowerCase()
        const before = told.get(key)
        if (before === state) continue
        tell(key, state)
        if (!state) changes.push({path: file, kind: 'deleted', folder: false})
        else if (before === undefined ? made : before === '') changes.push({path: file, kind: 'created', folder})
        // A folder is changed with each file in it, told for itself.
        else if (!folder) changes.push({path: file, kind: 'changed', folder})
    }
    run(changes)
}

function came(uri, made) {
    if (uri.scheme !== 'file' || IGNORED.test(pathOf(uri))) return
    waiting.set(pathOf(uri), (waiting.get(pathOf(uri)) ?? false) || made)
    timer ??= setTimeout(() => {
        timer = null
        flush()
    }, GATHER)
}

function watch(pattern) {
    const w = workspace.createFileSystemWatcher(pattern)
    watchers++
    w.onDidCreate(uri => came(uri, true))
    w.onDidChange(uri => came(uri, false))
    w.onDidDelete(uri => came(uri, false))
    return w
}

/** Folders followed: watched on their own only outside the workspace (its watcher has them). */
function settleFollowed() {
    for (const [dir, f] of followed) {
        const own = f.count > 0 && !workspace.getWorkspaceFolder(Uri.file(dir))
        if (own) f.watcher ??= watch(new RelativePattern(Uri.file(dir), '*'))
        else if (f.watcher) {
            f.watcher.dispose()
            watchers--
            f.watcher = null
        }
        if (f.count === 0) followed.delete(dir)
    }
}

/**
 * Tells `listener` what changes, at `step` of the sequence.
 * @param {string} step  one of `STEPS`
 * @param {(changes: Change[]) => void} listener
 */
function on(step, listener) {
    const set = listeners.get(step)
    if (!set) throw new Error(`no step ${step}`)
    set.add(listener)
    return new Disposable(() => set.delete(listener))
}

/** The file's changes told wherever it is, till disposed: the workspace's are anyway. @param {string} file */
function follow(file) {
    const dir = path.dirname(file)
    const f = followed.get(dir) ?? {count: 0, watcher: null}
    followed.set(dir, f)
    f.count++
    settleFollowed()
    let on = true
    return new Disposable(() => {
        if (!on) return
        on = false
        f.count--
        settleFollowed()
    })
}

/**
 * Is `file` on disk? Where that isn't what was known, the sequence is run
 * at once (the watcher's event, when it comes, isn't told again).
 * @param {string} file
 */
async function there(file) {
    const key = file.toLowerCase()
    const {state, folder} = await stateOf(file)
    if (!state && told.get(key) !== '') {
        tell(key, '')
        run([{path: file, kind: 'deleted', folder: false}])
    } else if (state && told.get(key) === '') {
        tell(key, state)
        run([{path: file, kind: 'created', folder}])
    }
    return !!state
}

/** Was `file` (or a folder it's in) told deleted, and is it still not there? For what's said of it late. @param {string} file */
function gone(file) {
    for (let at = file; path.dirname(at) !== at; at = path.dirname(at)) {
        if (told.get(at.toLowerCase()) === '') return !fs.existsSync(file)
    }
    return false
}

/** @param {import('vscode').ExtensionContext} context */
function registerDisk(context) {
    context.subscriptions.push(
        watch('**/*'),
        workspace.onDidChangeWorkspaceFolders(settleFollowed),
        new Disposable(() => {
            clearTimeout(timer)
            for (const f of followed.values()) f.watcher?.dispose()
        }),
    )
}

module.exports = {STEPS, registerDisk, on, follow, there, gone, touches, ran, watchers: () => watchers}
