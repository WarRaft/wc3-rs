/**
 * The tests in the editor, run by `run.js` in a VS Code of its own: the
 * World Editor driven as a user would (the page's messages through the
 * extension's `test` export), each step checked and written to `log.txt`.
 * Only the work in hand has steps: a step goes when its work is done.
 */
const vscode = require('vscode')
const fs = require('fs')
const path = require('path')

/**
 * The steps of the work in hand (`node e2e/run.js current`); `all` runs
 * every step.
 */
const CURRENT = ['test-setup']

const out = process.env.E2E_OUT
const map = process.env.E2E_MAP
const log = line => fs.appendFileSync(path.join(out, 'log.txt'), line + '\n')
const sleep = ms => new Promise(r => setTimeout(r, ms))

/** Waits for `what` to be truthy (and gives it back), or fails saying `why`. */
async function until(what, why, ms = 20000) {
    const end = Date.now() + ms
    for (;;) {
        const v = await what()
        if (v) return v
        if (Date.now() > end) throw new Error(`timed out: ${why}`)
        await sleep(100)
    }
}

let shots = 0
/**
 * A screenshot of the screen, named: asked of `run.js` (a file it
 * watches), so the terminal's Screen Recording is the one it needs.
 */
async function shot(name) {
    await sleep(800)
    const file = path.join(out, `${String(++shots).padStart(2, '0')}-${name}.png`)
    const done = path.join(out, 'shot.done')
    fs.rmSync(done, {force: true})
    fs.writeFileSync(path.join(out, 'shot.request'), file)
    const end = Date.now() + 10000
    while (!fs.existsSync(done) && Date.now() < end) await sleep(100)
    const said = fs.existsSync(done) ? fs.readFileSync(done, 'utf8') : 'run.js did not answer'
    log(said ? `  no screenshot: ${said.trim()}` : `  screenshot ${path.basename(file)}`)
}

function check(ok, what) {
    if (!ok) throw new Error(`failed: ${what}`)
    log(`  ok: ${what}`)
}

/**
 * The steps, in the order they run, each its name (`run.js`'s list),
 * whether it works in the World Editor (opened before the first of
 * those, closed after the last: `open`, `close`) and the steps it needs
 * run before it.
 */
async function steps(only) {
    const ext = vscode.extensions.all.find(e => e.packageJSON.name === 'wc3' && e.packageJSON.publisher === 'WarRaft')
    const api = (await ext.activate()).test
    await vscode.commands.executeCommand('workbench.action.closeAllEditors')
    // "Extensions are disabled" (the others are, on purpose): not in the screenshots.
    await vscode.commands.executeCommand('notifications.clearAll')
    const manifest = vscode.Uri.file(path.join(path.dirname(map), 'wc3.bni'))
    const root = path.dirname(manifest.fsPath)
    let we
    const open = async () => {
        log('the World Editor opened from the button over wc3.bni: the map shown, its terrain drawn')
        we = await vscode.commands.executeCommand('wc3.editor.open', manifest, {groupId: 1})
        check(!!we && api.worldEditors.get(root) === we, 'one editor, of the project')
        // (Reforged's storage, opened cold, takes a while: E2E_HD.)
        await until(() => we.map || we.error, 'the page shows the map', 180000)
        check(!!we.map, `the map shown${we.error ? `, not: ${we.error}` : ''}`)
        await until(() => we.drawn || we.error, 'the terrain drawn', 240000)
        check(!!we.drawn && !we.error, `the terrain drawn${we.error ? `, not: ${we.error}` : ''}`)
    }
    const close = async () => {
        await vscode.commands.executeCommand('wc3.editor.close', {root})
        check(!api.worldEditors.has(root), 'closed: no editor of the project')
        await vscode.commands.executeCommand('workbench.action.closeAllEditors')
    }
    const STEPS = [
        {name: 'test-setup', run: async () => {
            log("Test Map's setup on macOS: whether Wine is found, how to install it free; with a stand-in Wine (WC3_WINE) found")
            const setup = await vscode.commands.executeCommand('wc3.testMapSetup', vscode.Uri.file(path.join(root, 'wc3.bni')))
            check(setup.state().platform === process.platform, `the window: ${JSON.stringify(setup.state())}`)
            await shot('test-setup')
            const wine = path.join(root, 'wine-stand-in')
            fs.writeFileSync(wine, '')
            process.env.WC3_WINE = wine
            const s = setup.refresh()
            delete process.env.WC3_WINE
            check(s.wine === wine, `found: ${s.wine}`)
            setup.panel.dispose()
        }},
        {name: 'ai-editor', run: async () => {
            log("an AI file opened in the AI Editor: its tabs over its text, the objects named; a change on the page into the text, and the text's into the page")
            const file = path.join(root, 'GruntMaster.wai')
            fs.copyFileSync('/Volumes/TrascendSSD/Work/War3.mpq/extract/AI Scripts/GruntMaster.wai', file)
            await vscode.commands.executeCommand('vscode.open', vscode.Uri.file(file))
            const key = vscode.Uri.file(file).with({scheme: api.OBJECTS_SCHEME}).toString()
            const st = await until(() => api.aiEditors.get(key)?.rendered && api.aiEditors.get(key), 'the AI Editor shown', 60000)
            check(st.rendered.name === 'Grunt Master', `shown: ${st.rendered.name}`)
            const named = await until(() => st.rendered.named >= 4 && st.rendered, 'the objects named', 60000)
            check(named.named >= 4, `named: ${named.named} ids`)
            st.panel.webview.postMessage({type: 'page', page: 'building'})
            await until(() => st.rendered.page === 'building', 'the building tab')
            check(st.rendered.rows === 71, `build priorities: ${st.rendered.rows - 1}`)
            await shot('ai-editor-building')
            st.panel.webview.postMessage({type: 'page', page: 'attacking'})
            await until(() => st.rendered.page === 'attacking', 'the attacking tab')
            await shot('ai-editor-attacking')
            // The conditions as the trigger editor's phrases; a parameter changed.
            st.panel.webview.postMessage({type: 'page', page: 'conditions'})
            const phrases = await until(() => Object.keys(st.phrases ?? {}).length >= 15 && st.phrases, 'the conditions as phrases', 60000)
            const wood = Object.entries(phrases).find(([t]) => t === 'OperatorCompareInteger(GetWood(), OperatorLess, "400")')
            check(!!wood && /Current lumber amount/i.test(wood[1]) && wood[1].includes('400'), `Wood Low: ${wood && wood[1]}`)
            await shot('ai-editor-conditions')
            st.panel.webview.postMessage({type: 'setParam', index: 12, path: '2', kind: 'value', value: '300'})
            await until(() => st.document.getText().includes('test=OperatorCompareInteger(GetWood(), OperatorLess, "300")'), 'the parameter in the text')
            check(true, 'a parameter set through the phrase')
            // Its script, as World Editor exports it (byte for byte but the date).
            const out = path.join(root, 'GruntMaster.ai')
            await vscode.commands.executeCommand('wc3.ai.export', {uri: vscode.Uri.file(file).with({scheme: api.OBJECTS_SCHEME}).toString(), to: out})
            await until(() => st.exported === out, 'the script exported', 30000)
            const ours = fs.readFileSync(out, 'utf8').replace(/Date: .*\r\n/, '')
            const theirs = fs.readFileSync('/Volumes/TrascendSSD/Work/wai-rs/tests/blizzard/GruntMaster.ai', 'utf8').replace(/Date: .*\r\n/, '')
            const changedWood = theirs.replace('( GetWood(  ) < 400 )', '( GetWood(  ) < 300 )')
            check(ours === changedWood, `exported: ${ours.length} chars, as World Editor's (its Wood Low 300 now)`)
            // The page's change: into the text, saved into the file.
            st.panel.webview.postMessage({type: 'setName', name: 'Grunt Boss'})
            await until(() => st.document.getText().includes('name="Grunt Boss"'), 'the name in the text')
            await st.document.save()
            check(fs.readFileSync(file).includes(Buffer.from('Grunt Boss\0')), 'saved into the file')
            // The text's change: on the page.
            const edit = new vscode.WorkspaceEdit()
            const text = st.document.getText()
            const at = text.indexOf('name="Grunt Boss"')
            edit.replace(st.document.uri, new vscode.Range(st.document.positionAt(at), st.document.positionAt(at + 17)), 'name="Grunt King"')
            await vscode.workspace.applyEdit(edit)
            await until(() => st.rendered.name === 'Grunt King', 'the text\'s change on the page')
            check(true, 'the text\'s change shown')
            await vscode.commands.executeCommand('workbench.action.files.revert')
            await vscode.commands.executeCommand('workbench.action.closeAllEditors')
        }},
        {name: 'wai', run: async () => {
            log("an AI editor's file (.wai) shown as text, its conditions as a trigger's lines; an edit saved back into the file")
            const file = path.join(root, 'GruntMaster.wai')
            fs.copyFileSync('/Volumes/TrascendSSD/Work/War3.mpq/extract/AI Scripts/GruntMaster.wai', file)
            const before = fs.readFileSync(file)
            const doc = await vscode.workspace.openTextDocument(vscode.Uri.file(file).with({scheme: api.OBJECTS_SCHEME}))
            await vscode.window.showTextDocument(doc)
            const text = doc.getText()
            check(doc.languageId === 'wai' && text.startsWith('[wai]\nversion=2\nname="Grunt Master"\nrace=2\n'), `shown: ${text.split('\n').slice(0, 4).join(' | ')}`)
            check(/\n\[condition\]\nindex=0\nname="Barracks 2"\ntest=GetBooleanAnd\(condition:OperatorCompareBoolean\(/.test(text), 'a condition as a call')
            await until(() => api.serverStatus.steps().length === 0, 'the server idle', 30000)
            check(vscode.languages.getDiagnostics(doc.uri).filter(d => d.severity === vscode.DiagnosticSeverity.Error).length === 0, 'no problems')
            const edit = new vscode.WorkspaceEdit()
            const at = text.indexOf('name="Grunt Master"')
            edit.replace(doc.uri, new vscode.Range(doc.positionAt(at), doc.positionAt(at + 'name="Grunt Master"'.length)), 'name="Grunt Boss"')
            await vscode.workspace.applyEdit(edit)
            await doc.save()
            const after = fs.readFileSync(file)
            check(after.includes(Buffer.from('Grunt Boss\0')) && after.length === before.length - 2, `saved: ${after.length} bytes (${before.length} before)`)
            await shot('wai')
            await vscode.commands.executeCommand('workbench.action.closeAllEditors')
        }},
        {name: 'strings', run: async () => {
            log("a file's path and a frame's name where a declaration says one goes: one the project and the game don't have warned of")
            const dir = path.join(root, 'src')
            fs.mkdirSync(dir, {recursive: true})
            if (!fs.readFileSync(path.join(root, 'wc3.bni'), 'utf8').includes('sources=src')) {
                fs.writeFileSync(path.join(root, 'wc3.bni'), fs.readFileSync(path.join(root, 'wc3.bni'), 'utf8').replace('[map]', '[code]\nsources=src\n\n[map]'))
            }
            const file = path.join(dir, 'load.j')
            fs.writeFileSync(file, '// @param p @file\nfunction Model takes string p returns nothing\nendfunction\n// @param n @frame\nfunction Frame takes string n returns nothing\nendfunction\nfunction Main takes nothing returns nothing\n    call Model("Units\\\\Human\\\\Footman\\\\Footman")\n    call Model("Units\\\\Human\\\\Footman\\\\Nobody.mdx")\n    call Frame("EscMenuButtonTemplate")\n    call Frame("NoSuchFrame")\nendfunction\n')
            const doc = await vscode.workspace.openTextDocument(file)
            await vscode.window.showTextDocument(doc)
            const found = await until(() => {
                const d = vscode.languages.getDiagnostics(doc.uri)
                return d.length >= 2 && d
            }, 'the two warned of', 90000)
            const said = [...found].sort((a, b) => a.range.start.line - b.range.start.line).map(d => `${d.range.start.line}: ${d.message}`)
            check(said.length === 2 && /^8: 'Units\\Human\\Footman\\Nobody.mdx' is neither/.test(said[0]) && /^10: frame 'NoSuchFrame'/.test(said[1]), `warned: ${said.join('; ')}`)
            await shot('strings')
            await vscode.commands.executeCommand('workbench.action.closeAllEditors')
        }},
        {name: 'colors', run: async () => {
            log("a call's arguments its declaration says make a color: a color shown on them, a color picked written back as many numbers as they were")
            const dir = path.join(root, 'src')
            fs.mkdirSync(dir, {recursive: true})
            if (!fs.readFileSync(path.join(root, 'wc3.bni'), 'utf8').includes('sources=src')) {
                fs.writeFileSync(path.join(root, 'wc3.bni'), fs.readFileSync(path.join(root, 'wc3.bni'), 'utf8').replace('[map]', '[code]\nsources=src\n\n[map]'))
            }
            const file = path.join(dir, 'tint.j')
            fs.writeFileSync(file, "// @color r g b a\nfunction Tint takes integer r, integer g, integer b, integer a returns nothing\nendfunction\n// @color r g b\nfunction Paint takes integer r, integer g, integer b returns nothing\nendfunction\nfunction Main takes nothing returns nothing\n    call Tint(255, 128, 0, 255)\n    call Paint($ff, 0, 0)\nendfunction\n")
            const doc = await vscode.workspace.openTextDocument(file)
            await vscode.window.showTextDocument(doc)
            const colors = await until(async () => {
                const c = await vscode.commands.executeCommand('vscode.executeDocumentColorProvider', doc.uri)
                return c && c.length === 2 && c
            }, 'two colors', 60000)
            const [tint, paint] = colors.sort((a, b) => a.range.start.line - b.range.start.line)
            check(doc.getText(tint.range) === '255, 128, 0, 255' && Math.round(tint.color.green * 255) === 128, `Tint's: ${doc.getText(tint.range)}`)
            check(doc.getText(paint.range) === '$ff, 0, 0' && paint.color.red === 1, `Paint's: ${doc.getText(paint.range)}`)
            const said = async (c, range) => (await vscode.commands.executeCommand('vscode.executeColorPresentationProvider', new vscode.Color(0, 0.5, 1, 1), {uri: doc.uri, range})).map(p => p.label)
            check((await said(tint.color, tint.range)).includes('0, 128, 255, 255'), 'four written as four')
            check((await said(paint.color, paint.range)).includes('0, 128, 255'), 'three as three')
            await shot('colors')
            await vscode.commands.executeCommand('workbench.action.closeAllEditors')
        }},
        {name: 'rawcodes', run: async () => {
            log("an object's id where a function's doc comment says one goes: its hover names the object, one of no object warned of, typing one completes it")
            const dir = path.join(root, 'src')
            fs.mkdirSync(dir, {recursive: true})
            fs.writeFileSync(path.join(root, 'wc3.bni'), fs.readFileSync(path.join(root, 'wc3.bni'), 'utf8').replace('[map]', '[code]\nsources=src\n\n[map]'))
            const file = path.join(dir, 'make.j')
            fs.writeFileSync(file, "// Makes one.\n// @param t @rawcode unit The type.\nfunction Make takes integer t returns nothing\nendfunction\nfunction Main takes nothing returns nothing\n    call Make('hfoo')\n    call Make('h9z9')\nendfunction\n")
            const doc = await vscode.workspace.openTextDocument(file)
            await vscode.window.showTextDocument(doc)
            const warned = await until(() => {
                const d = vscode.languages.getDiagnostics(doc.uri).filter(d => (d.code?.value ?? d.code) === 'unknown-object' || /is no unit/.test(d.message))
                return d.length && d
            }, 'the unknown object warned of', 90000)
            check(warned.length === 1 && warned[0].range.start.line === 6 && /'h9z9' is no unit/.test(warned[0].message), `warned: ${warned.map(d => `${d.range.start.line}: ${d.message}`).join('; ')}`)
            const hovers = await until(async () => {
                const h = await vscode.commands.executeCommand('vscode.executeHoverProvider', doc.uri, new vscode.Position(5, 16))
                return h && h.length && h
            }, "a hover on 'hfoo'", 30000)
            const text = hovers.flatMap(h => h.contents.map(c => c.value ?? String(c))).join('\n')
            check(/'hfoo'`: \*\*.+\*\*, a unit/.test(text), `the hover: ${text.split('\n')[0]}`)
            const list = await vscode.commands.executeCommand('vscode.executeCompletionItemProvider', doc.uri, new vscode.Position(5, 17), "'")
            const ids = list.items.filter(i => i.kind === vscode.CompletionItemKind.Value).map(i => typeof i.label === 'string' ? i.label : i.label.label)
            check(ids.includes('hfoo') && ids.includes('hpea') && !ids.includes('AHbz'), `completed: ${ids.length} units, hfoo among them`)
            // Its link: the World Editor's object editor, the Footman picked.
            const links = await until(async () => {
                const l = await vscode.commands.executeCommand('vscode.executeLinkProvider', doc.uri)
                return l && l.some(k => String(k.target).startsWith('command:wc3.showObject')) && l
            }, 'a link on the rawcode', 30000)
            const link = links.find(k => String(k.target).startsWith('command:wc3.showObject') && k.range.start.line === 5)
            check(!!link && doc.getText(link.range) === 'hfoo', `linked: ${link && doc.getText(link.range)}`)
            const args = JSON.parse(decodeURIComponent(link.target.query))
            await vscode.commands.executeCommand('wc3.showObject', ...args)
            const we = api.worldEditors.get(root)
            const shown = await until(() => we?.objectShown?.id === 'hfoo' && we.objectShown, 'the Footman in the object editor', 240000)
            check(shown.kind === 0 && shown.open, `shown: units' ${shown.id}`)
            await shot('rawcode-object')
            await vscode.commands.executeCommand('wc3.editor.close', {root})
            await shot('rawcodes')
            await vscode.commands.executeCommand('workbench.action.closeAllEditors')
        }},
    ]
    // What's run: `only`'s names (all without it), with what they need.
    const names = new Set(only ?? STEPS.map(st => st.name))
    for (const n of names) if (!STEPS.some(st => st.name === n)) throw new Error(`no step ${n}: ${STEPS.map(st => st.name).join(', ')}`)
    for (const st of [...STEPS].reverse()) if (names.has(st.name)) for (const n of st.needs ?? []) names.add(n)
    const chosen = STEPS.filter(st => names.has(st.name))
    log(`steps: ${chosen.map(st => st.name).join(', ')}`)
    let opened = false
    for (const st of chosen) {
        if (st.editor && !opened) {
            await open()
            opened = true
        } else if (!st.editor && opened) {
            await close()
            opened = false
        }
        await st.run()
    }
    if (opened) await close()
}

module.exports.run = async () => {
    log(`e2e ${new Date().toISOString()}`)
    try {
        const which = process.env.E2E_STEPS || 'all'
        await steps(which === 'all' ? null : which === 'current' ? CURRENT : which.split(','))
        log('all passed')
    } catch (e) {
        log(`FAILED: ${e.stack || e.message}`)
        await shot('failed')
        throw e
    }
}
