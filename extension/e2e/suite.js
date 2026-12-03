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
const CURRENT = ['publish']

const out = process.env.E2E_OUT
const map = process.env.E2E_MAP
const log = line => fs.appendFileSync(path.join(out, 'log.txt'), line + '\n')
const sleep = ms => new Promise(r => setTimeout(r, ms))

/** The binary the extension runs: the packaged one. */
const binary = () => path.join(__dirname, '..', 'bin', 'wc3-macos')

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
        {name: 'publish', run: async () => {
            log('Publish to WarRaft: the map built (the check), uploaded with its version and its pictures (the minimap, the preview if it has one: WebP), the map\'s post made, titled as the map is named; the next version a post answering it; the version and the post written to wc3.bni; the post\'s text the project\'s README.md. Needs a WarRaft site (E2E_SITE, website-rs run with a Mongo) and a token made on it (E2E_SITE_TOKEN)')
            const site = process.env.E2E_SITE
            const token = process.env.E2E_SITE_TOKEN
            check(!!site && !!token, 'E2E_SITE and E2E_SITE_TOKEN given')
            await vscode.workspace.getConfiguration('wc3').update('warraft.url', site, vscode.ConfigurationTarget.Global)
            await api.warraft.setToken(token)
            const get = async route => (await fetch(`${site}/api/${route}`, {headers: {Authorization: `Bearer ${token}`, 'X-Lang': 'en'}})).json()

            // The post's text: the project's README.md, its own elements in
            // it (the site's), ours put first.
            fs.writeFileSync(path.join(root, 'README.md'), '<tags>jass</tags>\n# E2E map\n\nA map published by the tests.\n')
            // Not a semantic version: refused before anything's sent.
            check(await vscode.commands.executeCommand('wc3.publish', {manifest: manifest.fsPath, version: '1.0'}) === null, 'version 1.0 refused: not semantic')
            // wc3.bni's own text kept when [publish] is written.
            fs.appendFileSync(manifest.fsPath, '\n// kept\n')
            const first = await vscode.commands.executeCommand('wc3.publish', {manifest: manifest.fsPath, version: '1.0.0'})
            check(!!first?.post && first.post === first.mapPost, `the map's post made: ${JSON.stringify(first)}`)
            check(first.file.name === 'map.w3x' && first.file.version === '1.0.0' && first.file.size > 0, `the map uploaded as version 1.0.0: ${first.file.name} ${first.file.version} ${first.file.size}`)
            let text = fs.readFileSync(manifest.fsPath, 'utf8')
            check(text.includes('\n// kept\n') && text.endsWith(`[publish]\nversion=1.0.0\npost=${first.post}\n`), `wc3.bni: its text kept, [publish] version=1.0.0 and the post: ${JSON.stringify(text.slice(-70))}`)
            const p1 = (await get(`posts/${first.post}`)).post
            const webp = f => f?.type === 'image/webp' && f.size > 0
            check(webp(p1.minimap) && (p1.preview === null || webp(p1.preview)) && !p1.files.some(f => f.image), `the map's pictures, WebP, apart from its files: ${JSON.stringify({preview: p1.preview?.type ?? null, minimap: p1.minimap?.type})}`)
            check(!!p1.title && p1.text.includes('\n# E2E map') && p1.text.startsWith(`<title>${p1.title}</title>`) && ['map', 'jass'].every(id => p1.tags.some(t => t.id === id)) && p1.files[0]?.id === first.file.id, `the post: its title, #map, the file: ${JSON.stringify({title: p1.title, tags: p1.tags, files: p1.files.map(f => f.name)})}`)

            // A version's post: what's new only (CHANGELOG.md's section).
            fs.writeFileSync(path.join(root, 'CHANGELOG.md'), '# Changelog\n\n## [1.1.0] - 2026-12-03\n- Fixed the E2E bug\n\n## 1.0.0\n- First\n')
            // Versions only go up: the extension refuses, and the site too.
            check(await vscode.commands.executeCommand('wc3.publish', {manifest: manifest.fsPath, version: '1.0.0'}) === null, 'version 1.0.0 again refused')
            check(await vscode.commands.executeCommand('wc3.publish', {manifest: manifest.fsPath, version: '0.9.0'}) === null, 'version 0.9.0 refused: lower')
            const low = await fetch(`${site}/api/posts`, {method: 'POST', headers: {Authorization: `Bearer ${token}`, 'Content-Type': 'application/json'}, body: JSON.stringify({text: `<reply>${first.post}</reply>\n<files>${first.file.id}</files>\n\nagain`})})
            check(low.status === 409, `the site refuses a version not higher than the map's last: ${low.status}`)
            const usedBefore = (await get('files')).used
            const second = await vscode.commands.executeCommand('wc3.publish', {manifest: manifest.fsPath, version: '1.1.0'})
            check(second?.mapPost === first.post && second.post !== first.post, 'version 1.1.0: a post of its own, the map\'s the same')
            const p2 = (await get(`posts/${second.post}`))
            check(p2.post.answers.includes(first.post) && p2.post.files[0]?.version === '1.1.0' && p2.post.text.includes(`<reply>${first.post}</reply>`) && p2.post.title === `${p1.title} 1.1.0`, `it answers the map's post, its file 1.1.0: ${JSON.stringify(p2.post.answers)}`)
            check(p2.post.text.endsWith('\n\n- Fixed the E2E bug') && !p2.post.text.includes('E2E map') && !p2.post.text.includes('First') && !p2.post.tags.length && !p2.post.preview && !p2.post.minimap, `the version's post: what's new only, no README, tags or pictures: ${JSON.stringify(p2.post.text)}`)
            const p1again = await get(`posts/${first.post}`)
            check(p1again.thread.some(a => a.id === second.post), 'the map\'s post shows it in its thread')
            text = fs.readFileSync(manifest.fsPath, 'utf8')
            check(text.includes('version=1.1.0') && !text.includes('1.0.0') && text.includes('// kept'), 'wc3.bni: version=1.1.0')
            const mine = await get('files')
            check(mine.files.filter(f => f.name === 'map.w3x').length >= 2 && mine.files.filter(f => f.image).length === (p1.preview ? 2 : 1) && mine.used > 0, `the user's files: ${mine.files.length}, ${mine.used} bytes used of ${mine.limits.user}`)
            // An update (same major) replaces the version before it: not
            // counted, its link to the new one, the map's post shows that.
            const old = mine.files.find(f => f.id === first.file.id)
            check(old?.replaced_by === second.file.id && old.removes > Date.now() && mine.used === usedBefore - first.file.size + second.file.size, `1.0.0 replaced by 1.1.0, not counted: used ${usedBefore} → ${mine.used}`)
            const link = await fetch(`${site}${first.file.url}`, {redirect: 'manual'})
            check(link.status === 302 && link.headers.get('location')?.startsWith(`/files/${second.file.id}/`), `1.0.0's link leads to 1.1.0: ${link.status} ${link.headers.get('location')}`)
            check((await get(`posts/${first.post}`)).post.files[0]?.latest?.id === second.file.id, 'the map\'s post: its file the newest')
            // A major is another map: 1.1.0 kept.
            fs.appendFileSync(path.join(root, 'CHANGELOG.md'), '\n## 2.0.0\n- Remade\n')
            const third = await vscode.commands.executeCommand('wc3.publish', {manifest: manifest.fsPath, version: '2.0.0'})
            const after = await get('files')
            check(third?.file && !after.files.find(f => f.id === second.file.id)?.replaced_by && after.used === mine.used + third.file.size, `2.0.0 replaces nothing: used ${after.used}`)
            // What's new is never needed: without it the post is the version and its file.
            const bare = await vscode.commands.executeCommand('wc3.publish', {manifest: manifest.fsPath, version: '2.1.0'})
            const pb = bare?.post && (await get(`posts/${bare.post}`)).post
            check(pb && pb.text === `<title>${p1.title} 2.1.0</title>\n<reply>${first.post}</reply>\n<files>${bare.file.id}</files>`, `2.1.0 without what's new: ${JSON.stringify(pb?.text)}`)
            await shot('published')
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
