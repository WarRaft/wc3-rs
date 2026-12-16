'use strict'

/**
 * What every webview page of the extension has in its `<head>`:
 * `webview/kit.css` and `webview/kit.js` (tooltips, keys; FontAwesome's
 * icons, its fonts by `kit.css`). A page's Content-Security-Policy lets
 * them in with `style-src` and `font-src` of `webview.cspSource` and its
 * scripts' nonce.
 */

const crypto = require('crypto')
const {Uri} = require('vscode')

/** A page's scripts' nonce. */
const nonceOf = () => crypto.randomBytes(16).toString('hex')

/** Text in a page's HTML, an attribute's too (a page's own scripts: `kit.esc`). */
const esc = s => String(s).replace(/[&<>"]/g, c => ({'&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;'})[c])

/**
 * @param {import('vscode').Webview} webview
 * @param {import('vscode').Uri} extensionUri
 * @param {string} nonce  the page's scripts'
 */
function kitHead(webview, extensionUri, nonce) {
    const at = (...parts) => webview.asWebviewUri(Uri.joinPath(extensionUri, 'webview', ...parts))
    return `<link rel="stylesheet" href="${at('fontawesome', 'fontawesome.min.css')}">
<link rel="stylesheet" href="${at('kit.css')}">
<script nonce="${nonce}" src="${at('kit.js')}"></script>`
}

/** Work shorter than this isn't said. */
const SAID_AFTER_MS = 300
const SAID_EVERY_MS = 500

/**
 * A page told while it waits (`{type: 'busy', text}`, empty when it's
 * over): what the server is on now, else what's waited for, and for how
 * long; nothing of work under 300 ms.
 *
 * @param {(msg: {type: 'busy', text: string}) => void} post
 * @param {() => string[]} steps  the server's (`server-status.js`), outermost first
 * @returns {<T>(work: Promise<T>, what: string) => Promise<T>}  the work, said while it goes on
 */
function saidWhileBusy(post, steps) {
    /** @type {{what: string}[]} */
    const going = []
    let since = 0
    let timer
    let said = false
    const say = () => {
        const step = steps().at(-1)
        const what = step ? (step.length > 70 ? `…${step.slice(-69)}` : step) : going[0].what
        post({type: 'busy', text: `${what} · ${((Date.now() - since) / 1000).toFixed(1)} s`})
        said = true
        timer = setTimeout(say, SAID_EVERY_MS)
    }
    return async (work, what) => {
        const mine = {what}
        going.push(mine)
        if (going.length === 1) {
            since = Date.now()
            timer = setTimeout(say, SAID_AFTER_MS)
        }
        try {
            return await work
        } finally {
            going.splice(going.indexOf(mine), 1)
            if (!going.length) {
                clearTimeout(timer)
                if (said) post({type: 'busy', text: ''})
                said = false
            }
        }
    }
}

/**
 * `panel` as a page that says what's waited for (`what`), and what the
 * server is on meanwhile, while `work` goes on.
 *
 * @template T
 * @param {import('vscode').WebviewPanel} panel
 * @param {import('vscode').Uri} extensionUri
 * @param {Promise<T>} work
 * @param {string} what
 * @param {() => string[]} steps
 * @returns {Promise<T>}
 */
function waitingPage(panel, extensionUri, work, what, steps) {
    const {webview} = panel
    const nonce = nonceOf()
    webview.options = {enableScripts: true, localResourceRoots: [Uri.joinPath(extensionUri, 'webview')]}
    webview.html = `<!doctype html><html><head><meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src ${webview.cspSource} 'unsafe-inline'; font-src ${webview.cspSource}; script-src 'nonce-${nonce}'">
${kitHead(webview, extensionUri, nonce)}
<style>body { font-family: var(--vscode-font-family); color: var(--vscode-descriptionForeground); height: 100vh; margin: 0; display: flex; flex-direction: column; align-items: center; justify-content: center; }</style>
</head><body><p><i class="fa-solid fa-spinner fa-spin"></i> ${esc(what)}…</p><p id="busy"></p>
<script nonce="${nonce}">window.addEventListener('message', e => { if (e.data.type === 'busy') document.getElementById('busy').textContent = e.data.text })</script>
</body></html>`
    return saidWhileBusy(m => webview.postMessage(m), steps)(work, what)
}

module.exports = {kitHead, nonceOf, esc, saidWhileBusy, waitingPage}
