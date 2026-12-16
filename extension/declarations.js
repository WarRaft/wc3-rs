// The game's declarations from warraft.org: the natives, functions, types
// and globals of the game's scripts its posts describe (what a native
// does, `@pure`; its description; its post). Asked for as the server
// wants them and kept on the editor's side, not built into the server.
//
//   - The server says which names it looked up and hasn't
//     (`wanted`, protocol kind 137, each once): those kept are given at
//     the start already; the rest are asked for together (a moment's
//     wait gathers them; 500 names a request: `POST
//     /api/declarations/lookup` `{names, text: true}`), kept, and sent
//     (`encode.declarations`: every file checked again). A name no post
//     says is kept as none: not asked again.
//   - A hover that wanted one waits for it (3 s at most) and asks again,
//     so the first hover of a native has its post too.
//   - In the background, at the start and each hour: `GET
//     /api/declarations/version`; only when it changed, the `rev`s of
//     those kept (`lookup` without text, 500 a request), and those
//     changed asked for again (one gone: sent as gone).
//     `WC3: Check the Game's Declarations` does it now, the version not
//     looked at.
//   - Kept in the extension's storage, `declarations.json`: `{site,
//     version, names: {name: row or null}}`; another site
//     (`wc3.warraft.url`): begun again. `wc3 mcp` reads it
//     (`WC3_DECLARATIONS` when the editor starts it, else it finds it).

const fs = require('fs')
const path = require('path')
const {commands, window, workspace} = require('vscode')
const {encode} = require('./protocol')
const {pathOf} = require('./uris')

const BATCH = 500
const HOUR = 60 * 60 * 1000

/** @param {import('vscode').ExtensionContext} context */
function declarationsFile(context) {
    return path.join(pathOf(context.globalStorageUri), 'declarations.json')
}

function site() {
    return (workspace.getConfiguration('wc3').get('warraft.url') || 'https://warraft.org').replace(/\/+$/, '')
}

/**
 * @param {import('vscode').ExtensionContext} context
 * @param {(frame: Buffer) => void} send  to the server
 */
function registerDeclarations(context, send) {
    const file = declarationsFile(context)
    /** @type {{site: string, version: number, names: Record<string, any>}} */
    let kept = {site: site(), version: -1, names: {}}
    try {
        const k = JSON.parse(fs.readFileSync(file, 'utf8'))
        if (k && k.site === site() && k.names && typeof k.names === 'object') kept = k
    } catch {
        // None kept yet.
    }

    let saving = null
    const save = () => saving ??= setTimeout(() => {
        saving = null
        try {
            fs.mkdirSync(path.dirname(file), {recursive: true})
            fs.writeFileSync(file + '.tmp', JSON.stringify(kept))
            fs.renameSync(file + '.tmp', file)
        } catch (e) {
            console.error(`[wc3] declarations not kept: ${e.message}`)
        }
    }, 1000)

    const give = rows => {
        if (rows.length) send(encode.declarations(kept.site, JSON.stringify(rows)))
    }

    /** @param {string[]} names @param {boolean} text */
    const lookup = async (names, text) => {
        const out = []
        for (let i = 0; i < names.length; i += BATCH) {
            const r = await fetch(`${kept.site}/api/declarations/lookup`, {
                method: 'POST',
                headers: {'Content-Type': 'application/json', 'User-Agent': 'wc3-rs VS Code'},
                body: JSON.stringify({names: names.slice(i, i + BATCH), text}),
            })
            if (!r.ok) throw new Error(`${r.status} ${r.statusText}`)
            out.push(...await r.json())
        }
        return out
    }

    /** Asks for `names`: kept, sent. */
    const fetchNames = async names => {
        const rows = await lookup(names, true)
        const found = new Set(rows.map(r => r.name))
        for (const r of rows) kept.names[r.name] = r
        const gone = []
        for (const n of names) {
            if (found.has(n)) continue
            if (kept.names[n]) gone.push({name: n, declaration: null})
            kept.names[n] = null
        }
        save()
        give([...rows, ...gone])
    }

    // Wanted names gathered a moment, then asked for together.
    let queue = new Set()
    let timer = null
    /** @type {Promise<void> | null} */
    let fetching = null
    const flush = () => {
        timer = null
        const names = [...queue]
        queue = new Set()
        const run = (fetching ?? Promise.resolve()).then(() => fetchNames(names)).catch(e => {
            console.error(`[wc3] the game's declarations couldn't be asked for at ${kept.site} (${e.message})`)
        })
        fetching = run
        run.finally(() => {
            if (fetching === run) fetching = null
        })
    }

    /** @param {string[]} names  the server's wanted */
    const wanted = names => {
        for (const n of names) if (!(n in kept.names)) queue.add(n)
        if (queue.size && !timer) timer = setTimeout(flush, 50)
    }

    /** What's being asked for (a hover waits for it), else null. */
    const busy = () => {
        if (timer) {
            clearTimeout(timer)
            flush()
        }
        return fetching
    }

    /** @param {boolean} force  the version not looked at */
    const check = async force => {
        try {
            const r = await fetch(`${kept.site}/api/declarations/version`, {headers: {'User-Agent': 'wc3-rs VS Code'}})
            if (!r.ok) throw new Error(`${r.status} ${r.statusText}`)
            const {version} = await r.json()
            if (!force && version === kept.version) return 0
            const names = Object.keys(kept.names)
            const revs = new Map((await lookup(names, false)).map(r => [r.name, r.rev]))
            const changed = names.filter(n => {
                const k = kept.names[n]
                return k ? revs.get(n) !== k.rev : revs.has(n)
            })
            if (changed.length) await fetchNames(changed)
            kept.version = version
            save()
            return changed.length
        } catch (e) {
            console.error(`[wc3] the game's declarations couldn't be checked at ${kept.site} (${e.message})`)
            if (force) throw e
            return 0
        }
    }

    give(Object.values(kept.names).filter(Boolean))
    check(false)
    const hourly = setInterval(() => check(false), HOUR)

    context.subscriptions.push(
        {dispose: () => clearInterval(hourly)},
        commands.registerCommand('wc3.declarations.check', async () => {
            try {
                const n = await check(true)
                window.showInformationMessage(`WC3: the game's declarations checked at ${kept.site}: ${n} changed.`)
            } catch (e) {
                window.showErrorMessage(`WC3: the game's declarations couldn't be checked at ${kept.site} (${e.message}).`)
            }
        }),
        workspace.onDidChangeConfiguration(e => {
            if (!e.affectsConfiguration('wc3.warraft.url') || site() === kept.site) return
            // Another site: begun again (the server keeps what it had till it's given others).
            kept = {site: site(), version: -1, names: {}}
            save()
        }),
    )
    return {wanted, busy}
}

module.exports = {registerDeclarations, declarationsFile}
