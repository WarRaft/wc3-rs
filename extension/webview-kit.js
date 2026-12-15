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

module.exports = {kitHead, nonceOf, esc}
