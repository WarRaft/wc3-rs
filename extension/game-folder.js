'use strict'

/**
 * The game's folder, chosen: the one place that asks for one, checks it,
 * says its version and remembers it. Whoever needs a game asks here: a
 * new project, a project's `game=` (`wc3.project.setGame`), Test Map and
 * Project Settings (`chooseGame`), the model viewer's Game line (a model
 * in no project).
 *
 * - **Known** games: those remembered between runs (`wc3.games`, the last
 *   chosen first), then those the workspace's projects name.
 * - **Checked** by the binary (`wc3 game`, `server/src/game_folder.rs`):
 *   whether it's a game's folder, which, its version, whether Test Map
 *   runs it.
 * - **Remembered** whenever one is chosen, wherever. One that isn't there
 *   now (a disk taken out) is kept, and left out of what's offered.
 */

const fs = require('fs')
const path = require('path')
const {window, EventEmitter} = require('vscode')
const edit = require('./manifest-edit')
const {LOCAL_HEAD, localOf, textOf, settingsText, fileFor, relative, manifests, runWc3} = require('./project')
const {pathOf} = require('./uris')

/** Is `dir` a game's folder, at a glance (as `game_folder::is_game`): a Warcraft III install (its archives) or a Reforged one (CASC storage)? */
function isGame(dir) {
    try {
        const names = new Set(fs.readdirSync(dir).map(n => n.toLowerCase()))
        return ['war3.mpq', 'war3x.mpq', 'war3patch.mpq', '.build.info'].some(n => names.has(n))
    } catch {
        return false
    }
}

/** The games the project names, as written: those there, all. @param {string} manifest */
function gamesOf(manifest) {
    const raws = edit.get(settingsText(manifest), 'project', 'game')
    return {raws, here: raws.filter(r => isGame(path.resolve(path.dirname(manifest), edit.unvalue(r))))}
}

/**
 * The project's game made `game`: the file it's written in and its text
 * then. The project names games and none is on this computer: they're
 * another's, so this one goes into `wc3.local.bni` (over its folders that
 * are here), as does the first one named, unless it's in the project;
 * else where `[project]` is.
 * @param {string} manifest @param {string} game
 */
function projectGame(manifest, game) {
    const {raws, here} = gamesOf(manifest)
    const root = path.dirname(manifest)
    // One elsewhere on this computer is this person's too, when the
    // project names none yet.
    const another = !here.length && (raws.length > 0 || path.isAbsolute(relative(root, game)))
    const file = another ? localOf(manifest) : fileFor(manifest, 'project')
    const rest = another ? raws.filter(r => fs.existsSync(path.resolve(root, edit.unvalue(r)))) : []
    const text = textOf(file) || (file === manifest ? '' : LOCAL_HEAD)
    return {file, text: edit.set(text, 'project', 'game', [edit.value(relative(root, game)), ...rest])}
}

const KEY = 'wc3.games'
const MOST = 20

/**
 * @typedef {{folder: string, game: boolean, kind: 'classic' | 'reforged' | null, version: string | null, error: string | null, runs: string | null}} Checked
 * @typedef {ReturnType<typeof gameFolders>} Games
 */

/** A game as it's shown: `1.26.0.6401`, `Reforged 3.0.1.24371`. @param {Checked} c */
const versionOf = c => `${c.kind === 'reforged' ? 'Reforged ' : ''}${c.version ?? 'version not known'}`

/**
 * @param {import('vscode').ExtensionContext} context
 * @param {string} binary  the `wc3` binary
 */
function gameFolders(context, binary) {
    const changed = new EventEmitter()
    context.subscriptions.push(changed)
    const kept = () => /** @type {string[]} */ (context.globalState.get(KEY) ?? [])

    /** The games known, the last chosen first. @returns {Promise<string[]>} */
    async function known() {
        const all = new Set(kept().filter(isGame))
        for (const f of await manifests(50)) {
            try {
                for (const raw of edit.get(settingsText(pathOf(f)), 'project', 'game')) {
                    const g = path.resolve(path.dirname(pathOf(f)), edit.unvalue(raw))
                    if (isGame(g)) all.add(g)
                }
            } catch {}
        }
        return [...all]
    }

    /** `folders` checked. @param {string[]} folders @returns {Promise<Checked[]>} */
    async function check(folders) {
        if (!folders.length) return []
        const r = await runWc3(binary, ['game', ...folders])
        try {
            return JSON.parse(r.out)
        } catch {
            throw new Error(`wc3 game (${r.code}): ${r.err.trim() || r.out.trim()}`)
        }
    }

    /** `game` is the one now: first from here on, told to `onChange`. @param {string} game */
    async function remember(game) {
        if (kept()[0] === game) return
        await context.globalState.update(KEY, [game, ...kept().filter(g => g !== game)].slice(0, MOST))
        changed.fire(game)
    }

    /** Why `folder` can't be taken, or null: not a game's, or what `accept` says. */
    async function refused(folder, accept) {
        const [c] = await check([folder])
        return c.error ?? await accept?.(folder) ?? null
    }

    /**
     * A folder asked for by the system's dialog, until one is taken (and
     * remembered) or it's cancelled (null).
     * @param {{accept?: (folder: string) => Promise<string | null> | string | null}} [o]
     */
    async function browse({accept} = {}) {
        for (;;) {
            const folder = (await window.showOpenDialog({canSelectFolders: true, canSelectFiles: false, canSelectMany: false, title: 'The game\'s folder: Warcraft III or Reforged', openLabel: 'This Game'}))?.[0]?.fsPath
            if (!folder) return null
            const why = await refused(folder, accept)
            if (!why) {
                await remember(folder)
                return folder
            }
            if (!await window.showWarningMessage(`WC3: ${why}`, 'Choose Another…')) return null
        }
    }

    /**
     * A game asked for: one known, each with its version, or a folder
     * browsed to; `later` offers none for now.
     * @param {{title: string, later?: boolean, accept?: (folder: string) => Promise<string | null> | string | null}} o
     *   `accept`: why a game can't be taken here (null: it can), on top of the check.
     * @returns {Promise<string | null | undefined>} null: later; undefined: cancelled
     */
    async function pick({title, later = false, accept}) {
        const items = [
            ...(await check(await known())).map(c => ({label: `$(folder) ${path.basename(c.folder)}`, description: versionOf(c), detail: c.folder, game: c.folder})),
            {label: '$(folder-opened) Choose the Game\'s Folder…', description: 'Warcraft III 1.26, a Reforged install, UjAPI …', browse: true},
            ...(later ? [{label: '$(circle-slash) Later', description: 'game= in wc3.bni, when you have it', game: null}] : []),
        ]
        for (;;) {
            const picked = await window.showQuickPick(items, {title, placeHolder: 'Its files are under the map\'s', matchOnDetail: true})
            if (!picked) return undefined
            if (picked.browse) {
                const folder = await browse({accept})
                if (folder) return folder
                continue
            }
            if (!picked.game) return null
            const why = await refused(picked.game, accept)
            if (!why) {
                await remember(picked.game)
                return picked.game
            }
            window.showWarningMessage(`WC3: ${why}`)
        }
    }

    return {known, check, remember, browse, pick, onChange: changed.event}
}

module.exports = {gameFolders, isGame, versionOf, gamesOf, projectGame}
