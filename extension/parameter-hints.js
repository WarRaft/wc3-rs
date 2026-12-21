// The parameters of the call the cursor's put in, shown as it comes there:
// VS Code shows them as `(` and `,` are typed, and by Ctrl+Shift+Space,
// not for a cursor moved into a call written already. Once a call: closed
// (Escape), it's shown again when the cursor has left the call. What's
// shown is the signature help's (extension.js, the server's
// `index::signature_help`), VS Code's own setting for it
// (`editor.parameterHints.enabled`) kept to.

const {commands, window, workspace, TextEditorSelectionChangeKind} = require('vscode')

const WAIT = 120

/**
 * Where the call around `at` of a line opens (its `(`), or -1: outside
 * strings and the line's comment.
 *
 * @param {string} line
 * @param {number} at
 * @param {string} comment `//`, Lua's `--`
 */
function callAt(line, at, comment) {
    const open = []
    let quote = ''
    for (let i = 0; i < at; i++) {
        const c = line[i]
        if (quote) {
            if (c === '\\') i++
            else if (c === quote) quote = ''
        } else if (c === '"' || c === '\'') quote = c
        else if (line.startsWith(comment, i)) return -1
        else if (c === '(') open.push(i)
        else if (c === ')') open.pop()
    }
    while (open.length) {
        const i = open.pop()
        // `(a + b)`: no call.
        if (/\w\s*$/.test(line.slice(0, i))) return i
    }
    return -1
}

/** @param {string[]} languages */
function registerParameterHints(languages) {
    let last = ''
    /** @type {NodeJS.Timeout | undefined} */
    let timer
    const listener = window.onDidChangeTextEditorSelection(e => {
        const doc = e.textEditor.document
        if (e.textEditor !== window.activeTextEditor || !languages.includes(doc.languageId)) return
        clearTimeout(timer)
        const [s] = e.selections
        const open = e.selections.length === 1 && s.isEmpty ? callAt(doc.lineAt(s.active.line).text, s.active.character, doc.languageId === 'lua' ? '--' : '//') : -1
        const call = open < 0 ? '' : `${doc.uri}#${s.active.line}:${open}`
        if (call === last) return
        last = call
        if (!call || (e.kind !== TextEditorSelectionChangeKind.Mouse && e.kind !== TextEditorSelectionChangeKind.Keyboard)) return
        if (!workspace.getConfiguration('editor', doc).get('parameterHints.enabled', true)) return
        timer = setTimeout(() => commands.executeCommand('editor.action.triggerParameterHints'), WAIT)
    })
    return {dispose: () => { clearTimeout(timer); listener.dispose() }}
}

module.exports = {registerParameterHints, callAt}
