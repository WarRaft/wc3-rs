'use strict'

/**
 * A file dropped on a page's field from VS Code's Explorer (Shift held:
 * without it VS Code opens the file instead). The field says what it
 * takes (`data-drop`, `webview/kit.js`), the page asks, and here the file
 * becomes the field's text, or the user is told why it can't:
 *
 * - `texture`, `model`, `sound`, `any`: the path the game finds it by in
 *   the page's project (`wc3 tool game_path`, MCP's too);
 * - `file`, `folder`, `folderOrMap`: a setting's, from the project's
 *   folder;
 * - nothing: the field takes no file.
 */

const fs = require('fs')
const path = require('path')
const {window, Uri} = require('vscode')
const {manifestOf, relative, runWc3} = require('./project')
const {pathOf} = require('./uris')

/** @type {string} */
let binary

/** @param {string} wc3  the `wc3` binary */
const useBinary = wc3 => (binary = wc3)

/** What was dropped as the text of a field that takes `kind`; an error says why not. */
async function valueOf(uris, kind, place) {
    if (!kind) throw new Error("this field doesn't take a file")
    if (uris.length !== 1) throw new Error('one file at a time')
    const uri = Uri.parse(uris[0])
    const file = pathOf(uri)
    const name = path.basename(file)
    const manifest = place && manifestOf(place)
    if (!manifest) throw new Error('this is in no project (wc3.bni)')
    const root = path.dirname(manifest)
    if (['file', 'folder', 'folderOrMap'].includes(kind)) {
        const rel = path.relative(root, file)
        if (rel.startsWith('..') || path.isAbsolute(rel)) throw new Error(`${name} isn't in the project ${path.basename(root)}`)
        const stat = fs.statSync(file, {throwIfNoEntry: false})
        const fits = stat?.isDirectory() ? kind !== 'file' : stat && (kind === 'file' || (kind === 'folderOrMap' && /\.w3[xm]$/i.test(name)))
        if (!fits) throw new Error(`${name} isn't ${{file: 'a file', folder: 'a folder', folderOrMap: 'a folder or a map'}[kind]}`)
        return relative(root, file)
    }
    const args = {file, project: place, ...(kind === 'any' ? {} : {kind})}
    const {code, out, err} = await runWc3(binary, ['tool', 'game_path'], {input: JSON.stringify(args)})
    if (code) throw new Error(err.trim().replace(/^error: /, '') || `wc3 tool game_path: ${code}`)
    return JSON.parse(out).path
}

/**
 * Files dropped on `webview`'s fields taken.
 * @param {import('vscode').Webview} webview
 * @param {() => string | undefined} place  the file or folder whose project the page is of
 */
function takeDrops(webview, place) {
    return webview.onDidReceiveMessage(async m => {
        if (m.type !== 'fileDrop') return
        try {
            webview.postMessage({type: 'fileDropped', id: m.id, value: await valueOf(m.uris, m.kind, place())})
        } catch (e) {
            webview.postMessage({type: 'fileDropped', id: m.id, error: e.message})
            window.showErrorMessage(`WC3: ${e.message}`)
        }
    })
}

module.exports = {takeDrops, useBinary}
