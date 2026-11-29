'use strict'

/**
 * Test Map's setup where the Windows game can't run by itself
 * (`wc3.testMapSetup`: macOS, Linux): a window that says whether Wine is
 * found (as the server's `test_map::find_wine` looks: `WC3_WINE`, the
 * `PATH`, `/usr/local/bin`, `/opt/homebrew/bin`, and on macOS the `Wine
 * Devel`, `Wine Staging`, `Wine Stable` apps), and when it isn't, how to
 * install it free: Gcenx's builds of WineHQ's Wine on macOS (Homebrew's own
 * `wine-stable` cask was disabled, failing Gatekeeper), the distribution's
 * package on Linux. With Wine, Test Map runs `War3.exe` from the game's own
 * folder: nothing copied, no wrapper, nothing written into `wc3.bni`.
 * Reforged runs on macOS by itself, without Wine. Checked again every few
 * seconds while the window is open; a button runs Test Map.
 */

const fs = require('fs')
const os = require('os')
const path = require('path')
const {window, commands, env, Uri, ViewColumn} = require('vscode')

const GCENX_BUILDS = 'https://github.com/Gcenx/macOS_Wine_builds/releases'

/** Wine, as the server finds it (`test_map::find_wine`); `null` when it isn't. */
function findWine() {
    const isFile = p => {
        try {
            return fs.statSync(p).isFile()
        } catch {
            return false
        }
    }
    if (process.env.WC3_WINE && isFile(process.env.WC3_WINE)) return process.env.WC3_WINE
    const dirs = [...(process.env.PATH ?? '').split(path.delimiter).filter(Boolean), '/usr/local/bin', '/opt/homebrew/bin']
    for (const dir of dirs) for (const name of ['wine', 'wine64']) if (isFile(path.join(dir, name))) return path.join(dir, name)
    if (process.platform === 'darwin') {
        for (const apps of ['/Applications', path.join(os.homedir(), 'Applications'), path.join(os.homedir(), 'Library', 'Application Support', 'wc3', 'wine')]) {
            for (const app of ['Wine Devel.app', 'Wine Staging.app', 'Wine Stable.app']) {
                const wine = path.join(apps, app, 'Contents', 'Resources', 'wine', 'bin', 'wine')
                if (isFile(wine)) return wine
            }
        }
    }
    return null
}

const esc = s => String(s).replace(/[&<>"]/g, c => ({'&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;'})[c])

function page(wine, said) {
    const mac = process.platform === 'darwin'
    const button = (action, label) => `<button onclick="act('${action}')">${esc(label)}</button>`
    const install = mac
        ? `<p>Install Wine, free: Gcenx's builds of WineHQ's Wine (Homebrew's own <code>wine-stable</code> no longer installs, failing Gatekeeper). Either with Homebrew:</p>
<pre><code>brew tap gcenx/wine
brew install --cask wine@devel</code></pre>
<p>or download <code>wine-devel-…-osx64.tar.xz</code> from their releases, unpack it and drag <code>Wine Devel.app</code> into Applications (macOS asks once whether to open it).</p>
${button('download', 'Open Gcenx\'s releases')}`
        : `<p>Install Wine from your distribution (<code>sudo apt install wine</code>, <code>sudo dnf install wine</code> …).</p>`
    return `<!doctype html><html><head><meta charset="utf-8">
<style>
body { font-family: var(--vscode-font-family); color: var(--vscode-foreground); padding: 0 20px; max-width: 46em; }
code, pre { font-family: var(--vscode-editor-font-family); }
pre { background: var(--vscode-textCodeBlock-background); padding: 8px; }
button { background: var(--vscode-button-background); color: var(--vscode-button-foreground); border: 0; padding: 4px 12px; margin-right: 6px; font: inherit; cursor: pointer; }
.ok { color: var(--vscode-testing-iconPassed, #3c3); }
.said { color: var(--vscode-descriptionForeground); }
</style></head><body>
<h2>Test Map on ${mac ? 'macOS' : 'Linux'}</h2>
<p>Warcraft III before Reforged is a Windows game: Test Map runs its <code>War3.exe</code> with Wine, from the game's own folder (nothing copied, nothing to set up in wc3.bni).${mac ? ' Reforged runs on macOS by itself, without Wine: give the project its folder (<code>[project] game=</code>).' : ''}</p>
${wine ? `<p class="ok">✓ Wine: <code>${esc(wine)}</code></p>${button('test', 'Test Map')}` : `<p><b>Wine isn't found.</b></p>${install}${button('check', 'Check again')}`}
<p>Another way to run it (a wrapper, Proton …): say how in wc3.bni, and Test Map uses it:</p>
<pre><code>[test]
game="/path/to/Warcraft III"
command="wine","{exe}","-loadfile","{map}"</code></pre>
${said ? `<p class="said">${esc(said)}</p>` : ''}
<script>const vscode = acquireVsCodeApi(); function act(a) { vscode.postMessage({action: a}) }</script>
</body></html>`
}

/**
 * @returns {{open: (manifest: string) => object}} the window, for the tests: its `state()` and `act(action)`
 */
function registerTestSetup(context) {
    let current = null
    const open = manifest => {
        if (current) {
            current.panel.reveal()
            current.manifest = manifest
            current.refresh()
            return current
        }
        const panel = window.createWebviewPanel('wc3TestSetup', 'Test Map setup', ViewColumn.Active, {enableScripts: true})
        const me = {panel, manifest, said: '', wine: null}
        me.state = () => ({platform: process.platform, wine: me.wine})
        me.refresh = () => {
            me.wine = findWine()
            const html = page(me.wine, me.said)
            if (html !== me.html) panel.webview.html = me.html = html
            return me.state()
        }
        me.act = async action => {
            if (action === 'download') await env.openExternal(Uri.parse(GCENX_BUILDS))
            else if (action === 'test') {
                me.said = 'Test Map…'
                me.refresh()
                const r = await commands.executeCommand('wc3.testMap', Uri.file(me.manifest))
                me.said = r?.code === 0 ? 'The game started with the map.' : `Test Map: ${(r?.output ?? '').trim().split('\n').pop()}`
            }
            return me.refresh()
        }
        panel.webview.onDidReceiveMessage(m => me.act(m.action))
        // Checked again by itself: Wine installed while it's open.
        const timer = setInterval(() => me.refresh(), 3000)
        panel.onDidDispose(() => {
            clearInterval(timer)
            current = null
        })
        me.refresh()
        current = me
        return me
    }
    context.subscriptions.push({dispose: () => current?.panel.dispose()})
    return {open}
}

module.exports = {registerTestSetup, findWine}
