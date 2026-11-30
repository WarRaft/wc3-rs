'use strict'

/**
 * Each workspace folder with a project (a `wc3.bni` in it, or above a map
 * opened as a folder) has a `W3` badge in the Explorer (VS Code gives an
 * extension no icons of folders of its own, but badges and colours), and
 * says by its colour whether the server is still loading it: dimmed while
 * it does, yellow once its files are read and analyzed. The server loads every project in one pass, so all of them
 * become ready together, when the answer to a query sent after the
 * folders comes back (`QUERY.LOADED`: the server answers queries only
 * after the changes before them are analyzed).
 */

const fs = require('fs')
const path = require('path')
const {window, workspace, EventEmitter, FileDecoration, ThemeColor, RelativePattern} = require('vscode')

/** Is there a `wc3.bni` in `dir` or a folder above it? */
function underProject(dir) {
    for (let at = dir; ; at = path.dirname(at)) {
        if (fs.existsSync(path.join(at, 'wc3.bni'))) return true
        if (path.dirname(at) === at) return false
    }
}

/**
 * @param {import('vscode').ExtensionContext} context
 * @param {string} mapScheme  maps opened as folders
 * @returns {{loading(): void, loaded(): void, ready(): boolean, projects(): string[]}}
 */
function registerLoadingBadges(context, mapScheme) {
    const changed = new EventEmitter()
    /** The folders with a project, as URI strings. */
    let projects = new Set()
    let ready = false

    const findProjects = async () => {
        const found = new Set()
        for (const folder of workspace.workspaceFolders ?? []) {
            const {uri} = folder
            const has = uri.scheme === mapScheme
                ? underProject(path.dirname(uri.fsPath))
                : uri.scheme === 'file' && (underProject(uri.fsPath) || (await workspace.findFiles(new RelativePattern(folder, '**/wc3.bni'), null, 1)).length > 0)
            if (has) found.add(uri.toString())
        }
        projects = found
        changed.fire(undefined)
    }

    context.subscriptions.push(
        changed,
        window.registerFileDecorationProvider({
            onDidChangeFileDecorations: changed.event,
            provideFileDecoration(uri) {
                if (!projects.has(uri.toString())) return undefined
                const d = ready
                    ? new FileDecoration('W3', 'WC3 project (wc3.bni): loaded', new ThemeColor('charts.yellow'))
                    : new FileDecoration('W3', 'WC3 project (wc3.bni): the server is loading it…', new ThemeColor('descriptionForeground'))
                return d
            },
        }),
        workspace.onDidChangeWorkspaceFolders(findProjects),
    )
    findProjects()

    return {
        loading() {
            ready = false
            changed.fire(undefined)
        },
        loaded() {
            ready = true
            changed.fire(undefined)
        },
        // For the tests.
        ready: () => ready,
        projects: () => [...projects],
    }
}

module.exports = {registerLoadingBadges}
