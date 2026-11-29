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
const crypto = require('crypto')
const {window, workspace, commands, Uri, Range, WorkspaceEdit} = require('vscode')

/**
 * @param {import('vscode').ExtensionContext} context
 * @param {(kind: number, id: string, pos: {line: number, character: number}, text?: string) => Promise<any>} query
 * @param {Record<string, number>} QUERY
 * @param {(doc: import('vscode').TextDocument) => string} idOf
 * @param {string} OBJECTS_SCHEME
 */
function registerAiEditor(context, query, QUERY, idOf, OBJECTS_SCHEME) {
    const media = Uri.joinPath(context.extensionUri, 'webview')
    /** Open editors, by their document's URI, for the tests. */
    const editors = new Map()
    const editor = {
        resolveCustomTextEditor(document, panel) {
            const {webview} = panel
            webview.options = {enableScripts: true, localResourceRoots: [media]}
            const nonce = crypto.randomBytes(16).toString('base64')
            const asset = name => webview.asWebviewUri(Uri.joinPath(media, name))
            webview.html = `<!doctype html><html><head><meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src ${webview.cspSource}; script-src 'nonce-${nonce}'">
<link rel="stylesheet" href="${asset('ai.css')}">
</head><body><div id="root"></div>
<script nonce="${nonce}" src="${asset('ai.js')}"></script></body></html>`
            const state = {document, panel, shown: null}
            editors.set(document.uri.toString(), state)
            const send = () => {
                state.shown = document.getText()
                webview.postMessage({type: 'text', text: state.shown, file: path.basename(document.uri.fsPath)})
            }
            const changed = workspace.onDidChangeTextDocument(e => {
                if (e.document === document && document.getText() !== state.shown) send()
            })
            webview.onDidReceiveMessage(async msg => {
                if (msg.type === 'ready') send()
                else if (msg.type === 'edit' && msg.text !== document.getText()) {
                    // The whole text again: the page writes it as wai-rs does.
                    state.shown = msg.text
                    const edit = new WorkspaceEdit()
                    edit.replace(document.uri, new Range(0, 0, document.lineCount, 0), msg.text)
                    await workspace.applyEdit(edit)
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
        commands.registerCommand('wc3.ai.open', uri => {
            const file = uri instanceof Uri ? uri : window.activeTextEditor?.document.uri
            if (file) commands.executeCommand('vscode.openWith', Uri.file(file.fsPath).with({scheme: OBJECTS_SCHEME}), 'wc3.ai')
        }),
    )
    return editors
}

module.exports = {registerAiEditor}
