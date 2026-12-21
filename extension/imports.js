'use strict'

/**
 * `war3map.imp` looked at: the files World Editor's import manager put in
 * the map, as a tree, and that nothing needs the list, with a button that
 * deletes it. Never edited: the map's files are what's in the map. One
 * program reads it: Blizzard's World Editor, which saves only the files
 * on it (tried with wc3-we: the others are gone); the page says so.
 */

const BLIZZARDS = 'Only Blizzard\'s World Editor needs it: a map saved there keeps the files on this list and loses the others.'

const path = require('path')
const {Uri, commands, window, workspace} = require('vscode')
const {pathOf} = require('./uris')
const {kitHead, nonceOf, esc} = require('./webview-kit')

/** The files' paths as a tree: a folder's folders, then its files, each by name (a folder's name in any case is one). */
function treeOf(paths) {
    const root = {name: '', folders: new Map(), files: [], count: 0}
    for (const p of paths) {
        const parts = p.split(/[\\/]/).filter(Boolean)
        const name = parts.pop()
        if (!name) continue
        let at = root
        at.count++
        for (const part of parts) {
            const key = part.toLowerCase()
            if (!at.folders.has(key)) at.folders.set(key, {name: part, folders: new Map(), files: [], count: 0})
            at = at.folders.get(key)
            at.count++
        }
        at.files.push({name, path: p})
    }
    return root
}

const byName = (a, b) => a.name.localeCompare(b.name, undefined, {sensitivity: 'base', numeric: true})

function treeHtml(node) {
    const folders = [...node.folders.values()].sort(byName).map(f =>
        `<details open><summary><i class="fa-solid fa-folder"></i>${esc(f.name)}<span class="count">${f.count}</span></summary><div class="in">${treeHtml(f)}</div></details>`)
    const files = [...node.files].sort(byName).map(f => `<button class="file" data-path="${esc(f.path)}" title="${esc(f.path)}"><i class="fa-solid fa-file"></i>${esc(f.name)}</button>`)
    return folders.join('') + files.join('')
}

function page(webview, extensionUri, name, paths, error) {
    const nonce = nonceOf()
    const root = treeOf(paths)
    return `<!DOCTYPE html><html><head><meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src ${webview.cspSource} 'unsafe-inline'; font-src ${webview.cspSource}; script-src 'nonce-${nonce}'">
${kitHead(webview, extensionUri, nonce)}
<style>
body { padding: 16px 20px; color: var(--vscode-foreground); font: var(--vscode-font-size) var(--vscode-font-family); }
.note { display: flex; align-items: center; gap: 16px; max-width: 760px; margin-bottom: 16px; padding: 12px 16px; border: 1px solid var(--vscode-widget-border, var(--vscode-panel-border, #444)); border-radius: 6px; background: var(--vscode-editorWidget-background); }
.note div { flex: 1; line-height: 1.5; }
.note b { display: block; }
.note button { flex: none; padding: 5px 12px; border: 0; border-radius: 3px; background: var(--vscode-button-background); color: var(--vscode-button-foreground); font: inherit; cursor: pointer; }
.note button:hover { background: var(--vscode-button-hoverBackground); }
h2 { margin: 0 0 8px; font-size: 1.1em; font-weight: 600; }
.count { margin-left: 8px; color: var(--vscode-descriptionForeground); font-weight: normal; }
summary, .file { display: block; width: 100%; box-sizing: border-box; padding: 2px 6px; border: 0; border-radius: 3px; background: none; color: inherit; font: inherit; line-height: 1.5; text-align: left; cursor: pointer; }
summary { display: list-item; }
summary:hover, .file:hover { background: var(--vscode-list-hoverBackground); }
summary i, .file i { width: 1.4em; color: var(--vscode-descriptionForeground); }
.in { margin-left: 10px; padding-left: 10px; border-left: 1px solid var(--vscode-tree-indentGuidesStroke, #555); }
.error { color: var(--vscode-errorForeground); }
</style></head><body>
<div class="note"><div><b>${esc(name)} is of no use, it's safe to delete.</b>It's only the list World Editor's import manager kept. The game doesn't read it, and WarRaft takes every file in the map as it is. Deleting it deletes none of the files below. ${BLIZZARDS}</div><button id="delete">Delete ${esc(name)}</button></div>
${error ? `<p class="error">${esc(error)}</p>` : `<h2>Imported files<span class="count">${root.count}</span></h2>${treeHtml(root)}`}
<script nonce="${nonce}">
const vscode = acquireVsCodeApi()
document.getElementById('delete').onclick = () => vscode.postMessage({type: 'delete'})
for (const b of document.querySelectorAll('.file')) b.onclick = () => vscode.postMessage({type: 'open', path: b.dataset.path})
</script></body></html>`
}

/**
 * @param {import('vscode').ExtensionContext} context
 * @param {(name: string, data: Uint8Array) => Promise<string>} read  the list's paths, a line each (the server's)
 * @returns {import('vscode').Disposable}
 */
function registerImports(context, read) {
    /** The pages open, by their file: for the tests (`said`: what a page would say). */
    const views = new Map()
    const editor = {
        openCustomDocument: uri => ({uri, dispose() {}}),
        async resolveCustomEditor({uri}, panel) {
            const name = path.basename(pathOf(uri))
            panel.webview.options = {enableScripts: true, localResourceRoots: [Uri.joinPath(context.extensionUri, 'webview')]}
            const show = async () => {
                let paths = []
                let error = ''
                try {
                    paths = (await read(pathOf(uri), await workspace.fs.readFile(uri))).split('\n').filter(Boolean)
                } catch (e) {
                    error = e.message
                }
                panel.webview.html = page(panel.webview, context.extensionUri, name, paths, error)
            }
            /** Deleted once it's agreed to (`yes`: the tests, no window), the page closed. */
            const remove = async yes => {
                const sure = yes || await window.showWarningMessage(`Delete ${name}?`, {modal: true, detail: `Only the list is deleted. The imported files stay in the map.\n\n${BLIZZARDS}`}, 'Delete') === 'Delete'
                if (!sure) return
                // To the trash; what's in a map's archive has none.
                try {
                    await workspace.fs.delete(uri, {useTrash: uri.scheme === 'file'})
                } catch (e) {
                    window.showErrorMessage(`WC3: ${name} isn't deleted: ${e.message}`)
                    return
                }
                panel.dispose()
            }
            const said = async msg => {
                if (msg.type === 'delete') await remove(msg.yes)
                else if (msg.type === 'open') {
                    // Beside the list: the root (a folder, the map) it's of.
                    const file = Uri.joinPath(uri, '..', ...msg.path.split(/[\\/]/))
                    const there = await workspace.fs.stat(file).then(() => true, () => false)
                    if (there) await commands.executeCommand('vscode.open', file)
                    else window.showWarningMessage(`WC3: ${msg.path} isn't beside ${name}.`)
                }
            }
            panel.webview.onDidReceiveMessage(said)
            views.set(uri.toString(), {panel, said})
            panel.onDidDispose(() => views.delete(uri.toString()))
            await show()
        },
    }
    registerImports.views = views
    return window.registerCustomEditorProvider('wc3.imports', editor, {supportsMultipleEditorsPerDocument: false})
}

module.exports = {registerImports, treeOf, treeHtml}
