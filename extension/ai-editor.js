/**
 * The AI Editor (`wc3.ai`): World Editor's AI Editor over an AI file's
 * text form (`.wai`, shown under the objects' scheme as BNI by the server,
 * `wai-rs`). The text is the one truth: the page (`webview/ai.js`) reads
 * the text, shows it as the AI Editor's tabs (general, heroes, conditions,
 * building, harvesting, targets, attacking) and writes every change back
 * into the text as `wai-rs` writes it; the server checks and saves it as
 * always. An edit of the text elsewhere shows on the page at once. The
 * objects' names beside their ids come from the server (`OBJECT_NAMES`,
 * the project's game and map).
 */
const path = require('path')
const {window, workspace, commands, Uri, Range, WorkspaceEdit} = require('vscode')
const {kitHead, nonceOf} = require('./webview-kit')
const {takeDrops} = require('./file-drop')
const {TEXT_FORM, idOf, fileUri, textUri, pathOf} = require('./uris')

/**
 * @param {import('vscode').ExtensionContext} context
 * @param {(kind: number, id: string, pos: {line: number, character: number}, text?: string) => Promise<any>} query
 * @param {Record<string, number>} QUERY
 */
function registerAiEditor(context, query, QUERY) {
    const media = Uri.joinPath(context.extensionUri, 'webview')
    /** Open editors, by their document's URI, for the tests. */
    const editors = new Map()

    /**
     * The AI's script (`.ai`), as World Editor exports it, of the text as
     * it is now: written to `to`, else where the user picks (beside the
     * file, its name `.ai`). Where it went, or why not.
     */
    async function exportScript(state, to) {
        const {document} = state
        // World Editor's date, local time: `Sun Nov 29 10:44:57 2026`.
        const d = new Date()
        const two = n => String(n).padStart(2, '0')
        const date = `${['Sun', 'Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat'][d.getDay()]} ${['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'][d.getMonth()]} ${String(d.getDate()).padStart(2, ' ')} ${two(d.getHours())}:${two(d.getMinutes())}:${two(d.getSeconds())} ${d.getFullYear()}`
        const answer = await query(QUERY.AI_CONDITION, idOf(document), {line: 0, character: 4}, `${date}\n${document.getText()}`)
        let parsed = {}
        try {
            parsed = JSON.parse(answer?.text || '{}')
        } catch {}
        if (!parsed.script) {
            window.showErrorMessage(`WC3: can't export the AI script: ${parsed.error ?? 'no answer from the server'}`)
            return null
        }
        const file = pathOf(document.uri)
        const target = to ? Uri.file(to) : await window.showSaveDialog({
            defaultUri: Uri.file(path.join(path.dirname(file), path.basename(file).replace(/\.wai(\.bni)?$/i, '') + '.ai')),
            filters: {'AI script': ['ai']},
            title: 'Export AI Script',
        })
        if (!target) return null
        await workspace.fs.writeFile(target, Buffer.from(parsed.script, 'utf8'))
        state.exported = pathOf(target)
        window.setStatusBarMessage(`WC3: AI script exported to ${path.basename(pathOf(target))}`, 5000)
        return pathOf(target)
    }
    const editor = {
        resolveCustomTextEditor(document, panel) {
            const {webview} = panel
            webview.options = {enableScripts: true, localResourceRoots: [media]}
            const nonce = nonceOf()
            const asset = name => webview.asWebviewUri(Uri.joinPath(media, name))
            webview.html = `<!doctype html><html><head><meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src ${webview.cspSource}; font-src ${webview.cspSource}; script-src 'nonce-${nonce}'">
${kitHead(webview, context.extensionUri, nonce)}
<link rel="stylesheet" href="${asset('ai.css')}">
</head><body><div id="root"></div>
<script nonce="${nonce}" src="${asset('ai.js')}"></script></body></html>`
            const state = {document, panel, shown: null}
            editors.set(document.uri.toString(), state)
            const send = () => {
                state.shown = document.getText()
                webview.postMessage({type: 'text', text: state.shown, file: path.basename(pathOf(document.uri))})
            }
            const write = async text => {
                // Kept on disk as its text: what the author has there stays
                // but for what changed (`text_form::updated_ai`).
                if (TEXT_FORM.test(document.uri.path)) {
                    const answer = await query(QUERY.AI_CONDITION, idOf(document), {line: 0, character: 5}, `${document.getText()}\0${text}`)
                    text = JSON.parse(answer?.text || '{}').text ?? text
                }
                state.shown = text
                if (text === document.getText()) return
                const edit = new WorkspaceEdit()
                edit.replace(document.uri, new Range(0, 0, document.lineCount, 0), text)
                await workspace.applyEdit(edit)
            }
            const changed = workspace.onDidChangeTextDocument(e => {
                if (e.document === document && document.getText() !== state.shown) send()
            })
            takeDrops(webview, () => pathOf(document.uri))
            webview.onDidReceiveMessage(async msg => {
                if (msg.type === 'ready') send()
                else if (msg.type === 'edit' && msg.text !== document.getText()) {
                    // The whole text again: the page writes it as wai-rs does.
                    state.writing = (state.writing ?? Promise.resolve()).then(() => write(msg.text)).catch(e => console.error(e))
                } else if (msg.type === 'names') {
                    const answer = await query(QUERY.OBJECT_NAMES, idOf(document), {line: 0, character: 0}, msg.ids.join(','))
                    let names = {}
                    try {
                        names = JSON.parse(answer?.text || '{}')
                    } catch {}
                    webview.postMessage({type: 'names', names})
                } else if (msg.type === 'condition') {
                    // A test through the trigger editor's machinery (`ai::condition`).
                    const answer = await query(QUERY.AI_CONDITION, idOf(document), {line: 0, character: msg.op}, msg.query)
                    let parsed = {}
                    try {
                        parsed = JSON.parse(answer?.text || '{}')
                    } catch {}
                    webview.postMessage({type: 'condition', id: msg.id, answer: parsed})
                } else if (msg.type === 'export') {
                    await exportScript(state, msg.to)
                } else if (msg.type === 'openText') {
                    await window.showTextDocument(document, {viewColumn: panel.viewColumn, preview: false})
                } else if (msg.type === 'shown') {
                    state.page = msg.page
                } else if (msg.type === 'phrase') {
                    state.phrases = {...state.phrases, [msg.test]: msg.words}
                } else if (msg.type === 'rendered') {
                    state.rendered = msg
                }
            })
            panel.onDidDispose(() => {
                changed.dispose()
                editors.delete(document.uri.toString())
            })
        },
    }
    context.subscriptions.push(
        window.registerCustomEditorProvider('wc3.ai', editor, {supportsMultipleEditorsPerDocument: true, webviewOptions: {retainContextWhenHidden: true}}),
        // For the tests: export without a dialog (`{uri, to}`: the text's URI, the file).
        commands.registerCommand('wc3.ai.export', async ({uri, to}) => {
            const state = editors.get(uri)
            return state ? exportScript(state, to) : null
        }),
        commands.registerCommand('wc3.ai.open', uri => {
            const file = uri instanceof Uri ? uri : window.activeTextEditor?.document.uri
            if (file) commands.executeCommand('vscode.openWith', TEXT_FORM.test(file.path) ? fileUri(pathOf(file)) : textUri(pathOf(file)), 'wc3.ai')
        }),
    )
    return editors
}

module.exports = {registerAiEditor}
