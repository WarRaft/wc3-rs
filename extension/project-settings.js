'use strict'

/**
 * Project Settings (`wc3.projectSettings`: the button over `wc3.bni`, its
 * Explorer menu, the palette): every setting of the project on one page,
 * each with what it does, edited there. The page is another way to edit
 * `wc3.bni`'s text: a change goes into the document as it's made (the
 * file dirty, the rest of it as it was: `manifest-edit`), and the page
 * follows the text, saved or not. A section `wc3.local.bni` has is shown
 * from there, marked so, and changed there. What each setting is, and
 * what Test Map would run, the binary says (`wc3 settings`: `manifest_keys`,
 * `test_map::status`), from the unsaved text.
 *
 * Test Map's game folder is chosen here too (`chooseGame`): a folder
 * asked for by `game-folder.js`, checked by the same status (Warcraft III
 * 1.26a, or Reforged), and written into `wc3.bni` only when it is one.
 */

const fs = require('fs')
const path = require('path')
const {window, workspace, commands, Uri, ViewColumn} = require('vscode')
const edit = require('./manifest-edit')
const {LOCAL, localOf, textOf, settingsText, fileFor, writeSettings, runWc3, applyText, relative} = require('./project')
const {gamesOf, projectGame} = require('./game-folder')
const disk = require('./disk')
const {pathOf} = require('./uris')
const {kitHead, nonceOf} = require('./webview-kit')
const {takeDrops} = require('./file-drop')

/**
 * What `wc3 settings` says of the project in `root` whose settings in
 * force (`project.js` `settingsText`) are `text`: `{sections, tests}`.
 */
async function settingsOf(binary, root, text) {
    const r = await runWc3(binary, ['settings', '--project', root, '-'], {cwd: root, input: text})
    try {
        return JSON.parse(r.out)
    } catch {
        throw new Error(`wc3 settings (${r.code}): ${r.err.trim() || r.out.trim()}`)
    }
}

/** The document of `manifest`, opened (not shown). */
const documentOf = manifest => workspace.openTextDocument(Uri.file(manifest))

/**
 * Test Map's game folder chosen (`game-folder.js`), taken when Test Map
 * runs the project with it (the status of the text with it), and written:
 * `[project] game=` when the project has none here (`projectGame`), else
 * the `[test]` `name`'s `game=`. Saved, as Test Map reads the disk. Whether one was
 * written.
 * @param {import('./game-folder').Games} games
 * @param {string} [name] the `[test]`; else the default one
 */
async function chooseGame(binary, manifest, games, name = '') {
    const root = path.dirname(manifest)
    const plan = game => {
        const tests = edit.parse(settingsText(manifest)).filter(s => s.name === 'test')
        const index = Math.max(0, tests.findIndex(t => edit.unvalue(t.items.find(i => i.key === 'name')?.raw ?? '') === name))
        if (!gamesOf(manifest).here.length && !edit.get(settingsText(manifest), 'test', 'game', index).length) return projectGame(manifest, game)
        const file = fileFor(manifest, 'test')
        return {file, text: edit.set(textOf(file), 'test', 'game', [edit.value(relative(root, game))], index)}
    }
    const withGame = game => {
        const {file, text} = plan(game)
        return file === manifest ? edit.inForce(text, textOf(localOf(manifest))) : edit.inForce(textOf(manifest), text)
    }
    const game = await games.pick({
        title: 'The game Test Map runs: Warcraft III 1.26a or Reforged',
        accept: async folder => {
            const {tests} = await settingsOf(binary, root, withGame(folder))
            const st = tests.find(t => t.name === name) ?? tests[0]
            return st.error || (st.game ? null : 'not a Warcraft III folder')
        },
    })
    if (!game) return false
    const {file, text} = plan(game)
    await writeSettings(file, text)
    if (file !== manifest) window.showInformationMessage(`WC3: the game's folder is written in ${LOCAL}, your own settings.`)
    return true
}

/**
 * The settings of the page: for each section of `sections` (the
 * schema), its places in `text` (several `[build]`s, `[test]`s: with no
 * `[test]`, one of nothing but defaults), each the values of
 * its keys as read (`edit.unvalue`; a command, a player as written).
 */
function valuesOf(sections, text) {
    const parsed = edit.parse(text)
    const raw = new Set(['command', 'player'])
    return sections.map(s => {
        const places = parsed.filter(p => p.name === s.name)
        const at = (places.length ? places : s.name === 'build' ? [] : [null]).map(p => {
            const values = {}
            for (const k of s.keys) {
                const items = p ? p.items.filter(i => k.kind === 'player' ? /^player\d+$/.test(i.key) : i.key === k.name) : []
                values[k.name] = items.map(i => k.kind === 'player' ? `${i.key}=${i.raw.trim()}` : raw.has(k.kind) ? i.raw.trim() : edit.unvalue(i.raw))
            }
            return values
        })
        return {name: s.name, places: at}
    })
}

/** A value from the page as `wc3.bni` writes it. */
function encode(kind, v) {
    if (['flag', 'number', 'choice', 'command', 'pair'].includes(kind)) return v.trim()
    return edit.value(v)
}

/**
 * @param {import('vscode').ExtensionContext} context
 * @param {string} binary  `wc3`
 * @returns {{open: (manifest: string) => Promise<object>, pages: Map<string, object>}}
 */
function registerProjectSettings(context, binary, games) {
    const pages = new Map()
    const open = async manifest => {
        const known = pages.get(manifest)
        if (known) {
            known.panel.reveal()
            return known
        }
        const root = path.dirname(manifest)
        const doc = await documentOf(manifest)
        const panel = window.createWebviewPanel('wc3Settings', `Settings: ${path.basename(root)}`, ViewColumn.Active, {
            enableScripts: true, retainContextWhenHidden: true,
            localResourceRoots: [Uri.joinPath(context.extensionUri, 'webview')],
        })
        panel.iconPath = Uri.joinPath(context.extensionUri, 'icons', 'bni.svg')
        const me = {panel, manifest, root, schema: null, tests: null, said: ''}
        const at = (...p) => panel.webview.asWebviewUri(Uri.joinPath(context.extensionUri, 'webview', ...p))
        const nonce = nonceOf()
        panel.webview.html = `<!doctype html><html><head><meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src ${panel.webview.cspSource}; font-src ${panel.webview.cspSource}; script-src 'nonce-${nonce}';">
${kitHead(panel.webview, context.extensionUri, nonce)}
<link rel="stylesheet" href="${at('settings.css')}">
</head><body><main id="page"></main><script nonce="${nonce}" src="${at('settings.js')}"></script></body></html>`

        /** What the page shows: the settings as the text has them, Test Map's state. */
        me.state = () => ({root, sections: me.schema ?? [], values: me.schema ? valuesOf(me.schema, settingsText(manifest)) : [], local: (me.schema ?? []).map(s => s.name).filter(n => fileFor(manifest, n) !== manifest), written: Object.fromEntries(['build', 'test'].map(n => [n, edit.parse(settingsText(manifest)).filter(s => s.name === n).length])), tests: me.tests, said: me.said})
        const post = () => panel.webview.postMessage({type: 'state', ...me.state()})
        let asking = null
        /** The binary asked again (the text changed): the schema once, Test Map's state each time. */
        me.refresh = async () => {
            const text = settingsText(manifest)
            const ask = asking = settingsOf(binary, root, text).catch(e => ({error: e.message}))
            const r = await ask
            if (ask !== asking) return me.state()
            if (r.error) me.said = r.error
            else {
                me.schema = r.sections
                me.tests = r.tests
            }
            post()
            return me.state()
        }
        /** The section's file (`wc3.local.bni` when it's there) changed by `change`. */
        const write = async (section, change) => {
            const into = await documentOf(fileFor(manifest, section))
            await applyText(into, change(into.getText()))
        }
        const keyOf = (section, key) => me.schema?.find(s => s.name === section)?.keys.find(k => k.name === key)

        /** What the page asks (also the tests' way in). */
        me.receive = async m => {
            const text = settingsText(manifest)
            if (m.type === 'set') {
                const k = keyOf(m.section, m.key)
                if (!k) return
                if (k.kind === 'player') {
                    // Each `player<N>=...` as written: the old ones out, these in.
                    await write(m.section, text => {
                        let t = text
                        for (const p of edit.parse(t).filter(p => p.name === m.section)[m.index]?.items.filter(i => /^player\d+$/.test(i.key)) ?? []) t = edit.set(t, m.section, p.key, [], m.index)
                        for (const line of m.values.filter(v => v.trim())) {
                            const [key, ...rest] = line.split('=')
                            t = edit.set(t, m.section, key.trim(), [rest.join('=').trim()], m.index)
                        }
                        return t
                    })
                } else await write(m.section, text => edit.set(text, m.section, m.key, m.values.filter(v => v.trim() !== '').map(v => encode(k.kind, v)), m.index))
            } else if (m.type === 'browse') {
                const k = keyOf(m.section, m.key)
                const files = k?.kind === 'file' || k?.kind === 'folderOrMap'
                const picked = await window.showOpenDialog({
                    canSelectFolders: k?.kind !== 'file', canSelectFiles: files, canSelectMany: false,
                    defaultUri: Uri.file(root), title: `${m.section} ${m.key}`,
                    ...(k?.kind === 'folderOrMap' ? {filters: {'Folders and maps': ['w3x', 'w3m']}} : {}),
                })
                if (!picked?.length) return
                const values = valuesOf(me.schema, text).find(s => s.name === m.section)?.places[m.index]?.[m.key] ?? []
                const next = [...values]
                if (m.slot >= 0 && m.slot < next.length) next[m.slot] = relative(root, picked[0].fsPath)
                else next.push(relative(root, picked[0].fsPath))
                await write(m.section, text => edit.set(text, m.section, m.key, next.map(v => encode(k.kind, v)), m.index))
            } else if (m.type === 'addPart') {
                const name = m.name ?? await window.showInputBox({title: `A new ${m.section}`, prompt: m.section === 'build' ? 'Its name (debug, release ...)' : 'Its name (window, fullscreen, melee ...)', validateInput: v => /^[\w-]+$/.test(v) ? null : 'Letters, digits, _ and -'})
                if (!name) return
                await write(m.section, text => edit.addSection(text, m.section, [['name', name]]))
            } else if (m.type === 'removePart') {
                await write(m.section, text => edit.removeSection(text, m.section, m.index))
            } else if (m.type === 'chooseGame') {
                await chooseGame(binary, manifest, games, m.name)
            } else if (m.type === 'test') {
                me.said = 'Test Map…'
                post()
                const r = await commands.executeCommand('wc3.testMap', Uri.file(manifest), m.name)
                me.said = r?.code === 0 ? 'The game started with the map.' : r ? `Test Map: ${(r.output ?? '').trim().split('\n').pop()}` : ''
                post()
            } else if (m.type === 'openText') {
                await window.showTextDocument(m.local ? await documentOf(localOf(manifest)) : doc, ViewColumn.Beside)
            } else if (m.type === 'ready') post()
        }
        takeDrops(panel.webview, () => manifest)
        panel.webview.onDidReceiveMessage(m => me.receive(m).catch(e => window.showErrorMessage(`WC3: ${e.message}`)))
        let timer
        const again = () => {
            post()
            clearTimeout(timer)
            timer = setTimeout(() => me.refresh(), 300)
        }
        const changed = workspace.onDidChangeTextDocument(e => {
            if (e.document === doc || pathOf(e.document.uri) === localOf(manifest)) again()
        })
        // wc3.local.bni made, changed or gone while it isn't open.
        const onDisk = disk.on('views', changes => { if (changes.some(c => disk.touches(c, localOf(manifest)))) again() })
        panel.onDidDispose(() => {
            changed.dispose()
            onDisk.dispose()
            clearTimeout(timer)
            pages.delete(manifest)
        })
        pages.set(manifest, me)
        await me.refresh()
        return me
    }
    context.subscriptions.push({dispose: () => [...pages.values()].forEach(p => p.panel.dispose())})
    return {open, pages}
}

module.exports = {registerProjectSettings, chooseGame, settingsOf, applyText, valuesOf}
