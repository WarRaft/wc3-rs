// The game's declarations from warraft.org: every native, function, type
// and global of the game's scripts its posts describe (what a native does,
// `@pure`; its description; its post), downloaded by the editor and kept
// on its side, not built into the server.
//
//   - Kept in the extension's storage, `declarations.json`: `{site,
//     fetched, declarations}`, `declarations` the site's
//     `/api/declarations/all` as it gave it.
//   - At the start the kept copy goes to the server (`encode.declarations`:
//     every file checked again); then, a day after it was downloaded (or
//     none kept, or another site: `wc3.warraft.url`), downloaded again in
//     the background and sent. `WC3: Download the Game's Declarations`
//     downloads it now.
//   - `wc3 mcp`, which the editor starts, reads the same file
//     (`WC3_DECLARATIONS`).
//   - Without it (never downloaded, offline) the game's natives are what
//     its scripts declare: no descriptions, no posts, no `@pure`.

const fs = require('fs')
const path = require('path')
const {commands, window, workspace} = require('vscode')
const {encode} = require('./protocol')

const DAY = 24 * 60 * 60 * 1000

/** @param {import('vscode').ExtensionContext} context */
function declarationsFile(context) {
    return path.join(context.globalStorageUri.fsPath, 'declarations.json')
}

function site() {
    return (workspace.getConfiguration('wc3').get('warraft.url') || 'https://warraft.org').replace(/\/+$/, '')
}

/**
 * @param {import('vscode').ExtensionContext} context
 * @param {(frame: Buffer) => void} send  to the server
 */
function registerDeclarations(context, send) {
    const file = declarationsFile(context)
    /** @returns {{site: string, fetched: number, declarations: unknown[]} | null} */
    const kept = () => {
        try {
            return JSON.parse(fs.readFileSync(file, 'utf8'))
        } catch {
            return null
        }
    }
    const give = k => send(encode.declarations(k.site, JSON.stringify(k.declarations)))

    let downloading = null
    /** @param {boolean} said  tell the user how it went */
    const download = said => downloading ??= (async () => {
        const from = site()
        try {
            const r = await fetch(`${from}/api/declarations/all`, {headers: {'User-Agent': 'wc3-rs VS Code'}})
            if (!r.ok) throw new Error(`${r.status} ${r.statusText}`)
            const declarations = await r.json()
            if (!Array.isArray(declarations)) throw new Error('not a list of declarations')
            const k = {site: from, fetched: Date.now(), declarations}
            fs.mkdirSync(path.dirname(file), {recursive: true})
            fs.writeFileSync(file + '.tmp', JSON.stringify(k))
            fs.renameSync(file + '.tmp', file)
            give(k)
            if (said) window.showInformationMessage(`WC3: ${declarations.length} declarations from ${from}.`)
        } catch (e) {
            const message = `WC3: the game's declarations couldn't be downloaded from ${from} (${e.message}).`
            if (said) window.showErrorMessage(message)
            else console.error(`[wc3] ${message}`)
        } finally {
            downloading = null
        }
    })()

    const k = kept()
    if (k && Array.isArray(k.declarations)) give(k)
    if (!k || k.site !== site() || !(Date.now() - k.fetched < DAY)) download(false)

    context.subscriptions.push(
        commands.registerCommand('wc3.declarations.download', () => download(true)),
        workspace.onDidChangeConfiguration(e => {
            if (e.affectsConfiguration('wc3.warraft.url')) download(false)
        }),
    )
}

module.exports = {registerDeclarations, declarationsFile}
