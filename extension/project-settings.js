'use strict'

/**
 * Project Settings (`wc3.projectSettings`: the button over `wc3.bni`, its
 * Explorer menu, the palette): every setting of the project on one page,
 * each with what it does, edited there. The page is another way to edit
 * `wc3.bni`'s text: a change goes into the document as it's made (the
 * file dirty, the rest of it as it was: `manifest-edit`), and the page
 * follows the text, saved or not. What each setting is, and what Test
 * Map would run, the binary says (`wc3 settings`: `manifest_keys`,
 * `test_map::status`), from the unsaved text.
 *
 * Test Map's game folder is chosen here too (`chooseGame`): a folder
 * asked for, checked by the same status (Warcraft III 1.26a, or
 * Reforged), and written into `wc3.bni` only when it is one.
 */

const fs = require('fs')
const path = require('path')
const {spawn} = require('child_process')
const {window, workspace, commands, Uri, ViewColumn, WorkspaceEdit, Range, Position} = require('vscode')
const edit = require('./manifest-edit')
const {kitHead} = require('./webview-kit')

/**
 * What `wc3 settings` says of the project in `root` whose manifest's text
 * is `text`: `{sections, test}`.
 */
function settingsOf(binary, root, text) {
    return new Promise((resolve, reject) => {
        const child = spawn(binary, ['settings', '--project', root, '-'], {cwd: root})
        let out = ''
        let err = ''
        child.stdout.on('data', d => { out += d })
        child.stderr.on('data', d => { err += d })
        child.on('error', reject)
        child.on('close', code => {
            try {
                resolve(JSON.parse(out))
            } catch {
                reject(new Error(`wc3 settings (${code}): ${err.trim() || out.trim()}`))
            }
        })
        child.stdin.end(text)
    })
}

/** The document of `manifest`, opened (not shown). */
const documentOf = manifest => workspace.openTextDocument(Uri.file(manifest))

/** `doc`'s text made `after`, by the smallest edit (`edit.lineDiff`). */
async function applyText(doc, after) {
    const before = doc.getText()
    if (before === after) return true
    const nl = before.includes('\r\n') ? '\r\n' : '\n'
    const {start, end, lines} = edit.lineDiff(before, after)
    const count = doc.lineCount
    const e = new WorkspaceEdit()
    if (start >= count) e.insert(doc.uri, doc.lineAt(count - 1).range.end, nl + lines.join(nl))
    else if (end < count) e.replace(doc.uri, new Range(new Position(start, 0), new Position(end, 0)), lines.map(l => l + nl).join(''))
    else e.replace(doc.uri, new Range(new Position(start, 0), doc.lineAt(count - 1).range.end), lines.join(nl))
    return workspace.applyEdit(e)
}

/** A path as `wc3.bni` writes it: relative to the project when it's inside, with `/`. */
function relative(root, file) {
    const rel = path.relative(root, file)
    return !rel.startsWith('..') && !path.isAbsolute(rel) ? rel.split(path.sep).join('/') || '.' : file.split(path.sep).join('/')
}

/**
 * Test Map's game folder chosen: a folder asked for, checked (the status
 * of the text with it), and written: `[project] game=` when the project
 * has none, else `[test] game=`. Saved, as Test Map reads the disk.
 * Whether one was written.
 */
async function chooseGame(binary, manifest) {
    const root = path.dirname(manifest)
    for (;;) {
        const picked = await window.showOpenDialog({
            canSelectFolders: true, canSelectFiles: false, canSelectMany: false,
            title: 'The Warcraft III folder: 1.26a (War3.exe, Game.dll) or Reforged',
            openLabel: 'Use This Folder',
        })
        if (!picked?.length) return false
        const doc = await documentOf(manifest)
        const text = doc.getText()
        const v = edit.value(relative(root, picked[0].fsPath))
        const after = edit.get(text, 'project', 'game').length ? edit.set(text, 'test', 'game', [v]) : edit.set(text, 'project', 'game', [v])
        const st = (await settingsOf(binary, root, after)).test
        if (st.error || !st.game) {
            const again = await window.showErrorMessage(`WC3: ${st.error || 'not a Warcraft III folder'}`, 'Choose Another…')
            if (again) continue
            return false
        }
        await applyText(doc, after)
        await doc.save()
        return true
    }
}

/**
 * The settings of the page: for each section of `sections` (the
 * schema), its places in `text` (several `[build]`s), each the values of
 * its keys as read (`edit.unvalue`; a command, a player as written).
 */
function valuesOf(sections, text) {
    const parsed = edit.parse(text)
    const raw = new Set(['command', 'player'])
    return sections.map(s => {
        const places = parsed.filter(p => p.name === s.name)
        const at = (places.length ? places : s.many ? [] : [null]).map(p => {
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
    if (['flag', 'number', 'choice', 'command'].includes(kind)) return v.trim()
    return edit.value(v)
}

/**
 * @param {import('vscode').ExtensionContext} context
 * @param {string} binary  `wc3`
 * @returns {{open: (manifest: string) => Promise<object>, pages: Map<string, object>}}
 */
function registerProjectSettings(context, binary) {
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
        const me = {panel, manifest, root, schema: null, test: null, said: ''}
        const at = (...p) => panel.webview.asWebviewUri(Uri.joinPath(context.extensionUri, 'webview', ...p))
        const nonce = Math.random().toString(36).slice(2)
        panel.webview.html = `<!doctype html><html><head><meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src ${panel.webview.cspSource}; font-src ${panel.webview.cspSource}; script-src 'nonce-${nonce}';">
${kitHead(panel.webview, context.extensionUri, nonce)}
<link rel="stylesheet" href="${at('settings.css')}">
</head><body><main id="page"></main><script nonce="${nonce}" src="${at('settings.js')}"></script></body></html>`

        /** What the page shows: the settings as the text has them, Test Map's state. */
        me.state = () => ({root, sections: me.schema ?? [], values: me.schema ? valuesOf(me.schema, doc.getText()) : [], test: me.test, said: me.said})
        const post = () => panel.webview.postMessage({type: 'state', ...me.state()})
        let asking = null
        /** The binary asked again (the text changed): the schema once, Test Map's state each time. */
        me.refresh = async () => {
            const text = doc.getText()
            const ask = asking = settingsOf(binary, root, text).catch(e => ({error: e.message}))
            const r = await ask
            if (ask !== asking) return me.state()
            if (r.error) me.said = r.error
            else {
                me.schema = r.sections
                me.test = r.test
            }
            post()
            return me.state()
        }
        const write = after => applyText(doc, after)
        const keyOf = (section, key) => me.schema?.find(s => s.name === section)?.keys.find(k => k.name === key)

        /** What the page asks (also the tests' way in). */
        me.receive = async m => {
            const text = doc.getText()
            if (m.type === 'set') {
                const k = keyOf(m.section, m.key)
                if (!k) return
                if (k.kind === 'player') {
                    // Each `player<N>=...` as written: the old ones out, these in.
                    let t = text
                    for (const p of edit.parse(t).filter(p => p.name === m.section)[m.index]?.items.filter(i => /^player\d+$/.test(i.key)) ?? []) t = edit.set(t, m.section, p.key, [], m.index)
                    for (const line of m.values.filter(v => v.trim())) {
                        const [key, ...rest] = line.split('=')
                        t = edit.set(t, m.section, key.trim(), [rest.join('=').trim()], m.index)
                    }
                    await write(t)
                } else await write(edit.set(text, m.section, m.key, m.values.filter(v => v.trim() !== '').map(v => encode(k.kind, v)), m.index))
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
                await write(edit.set(text, m.section, m.key, next.map(v => encode(k.kind, v)), m.index))
            } else if (m.type === 'addBuild') {
                const name = m.name ?? await window.showInputBox({title: 'A new build', prompt: 'Its name (debug, release ...)', validateInput: v => /^[\w-]+$/.test(v) ? null : 'Letters, digits, _ and -'})
                if (!name) return
                await write(edit.addSection(text, 'build', [['name', name]]))
            } else if (m.type === 'removeBuild') {
                await write(edit.removeSection(text, 'build', m.index))
            } else if (m.type === 'chooseGame') {
                await chooseGame(binary, manifest)
            } else if (m.type === 'test') {
                me.said = 'Test Map…'
                post()
                const r = await commands.executeCommand('wc3.testMap', Uri.file(manifest))
                me.said = r?.code === 0 ? 'The game started with the map.' : r ? `Test Map: ${(r.output ?? '').trim().split('\n').pop()}` : ''
                post()
            } else if (m.type === 'openText') {
                await window.showTextDocument(doc, ViewColumn.Beside)
            } else if (m.type === 'ready') post()
        }
        panel.webview.onDidReceiveMessage(m => me.receive(m).catch(e => window.showErrorMessage(`WC3: ${e.message}`)))
        let timer
        const changed = workspace.onDidChangeTextDocument(e => {
            if (e.document !== doc) return
            post()
            clearTimeout(timer)
            timer = setTimeout(() => me.refresh(), 300)
        })
        panel.onDidDispose(() => {
            changed.dispose()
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
