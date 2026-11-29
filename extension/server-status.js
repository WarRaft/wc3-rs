'use strict'

/**
 * What the language server is busy with, in the status bar, and a log of
 * it in the "WC3 Server" output (with what the server writes to stderr).
 *
 * The server's model is one thread: while it loads projects, reads maps
 * or analyzes files, every request about code waits (a map's folder in
 * the Explorer and a texture don't: they're answered on a thread of their
 * own). It says what it's on (`Status` messages, `server/src/status.rs`):
 * its steps, the outermost first, only for work that has lasted 300 ms
 * or more, and none when it's done. The item shows the innermost step and
 * for how long the work has gone on; its tooltip, all the steps and how
 * many requests of the editor wait. The log has each piece of work as it
 * starts, and each step that took a second or more with how long, so a slow
 * start can be read afterwards
 * (WC3: Show Server Log, or a click on the item).
 */

const {window, commands, StatusBarAlignment} = require('vscode')

const SHOW_LOG = 'wc3.showServerLog'

/** Steps shorter than this aren't logged when they end. */
const LOG_AFTER_MS = 1000

/**
 * @param {import('vscode').ExtensionContext} context
 * @param {() => number} waiting  how many requests wait for the server
 */
function createServerStatus(context, waiting) {
    const output = window.createOutputChannel('WC3 Server')
    const item = window.createStatusBarItem('wc3.server', StatusBarAlignment.Left, 0)
    item.name = 'WC3 Server'
    item.command = SHOW_LOG
    context.subscriptions.push(output, item, commands.registerCommand(SHOW_LOG, () => output.show(true)))

    /** The steps under way, outermost first, each with when it was seen. */
    let steps = /** @type {{text: string, since: number}[]} */ ([])
    let timer = /** @type {NodeJS.Timeout | undefined} */ (undefined)

    const time = ms => new Date(ms).toLocaleTimeString()
    const seconds = ms => `${(ms / 1000).toFixed(ms < 10000 ? 1 : 0)} s`
    /** What the tests (`e2e/`) look at: every update's steps, the log's lines. */
    const seen = /** @type {string[][]} */ ([])
    const logged = /** @type {string[]} */ ([])
    const log = line => {
        output.appendLine(`[${time(Date.now())}] ${line}`)
        logged.push(line)
        if (logged.length > 500) logged.shift()
    }

    const render = () => {
        if (steps.length === 0) {
            item.hide()
            return
        }
        const now = Date.now()
        const inner = steps[steps.length - 1]
        const text = inner.text.length > 60 ? `…${inner.text.slice(-59)}` : inner.text
        item.text = `$(loading~spin) WC3: ${text} · ${seconds(now - steps[0].since)}`
        const lines = steps.map((s, i) => `${'  '.repeat(i)}${s.text} (${seconds(now - s.since)})`)
        const n = waiting()
        if (n) lines.push('', `${n} request${n === 1 ? '' : 's'} of the editor waiting`)
        lines.push('', 'Click for the log')
        item.tooltip = lines.join('\n')
        item.show()
    }

    /**
     * The server's steps now. A step is known by its text: files analyzed
     * side by side end in any order, and the others keep their times.
     *
     * @param {string[]} texts
     */
    const update = texts => {
        const now = Date.now()
        seen.push([...texts])
        if (seen.length > 500) seen.shift()
        const left = [...steps]
        const next = texts.map((text, depth) => {
            const i = left.findIndex(s => s.text === text)
            if (i >= 0) return left.splice(i, 1)[0]
            // Only the outermost is logged as it starts: inner ones come
            // and go too fast, and the slow ones are logged as they end.
            if (depth === 0) log(text)
            return {text, since: now}
        })
        for (const s of left) {
            const took = now - s.since
            if (took >= LOG_AFTER_MS) log(`done in ${seconds(took)}: ${s.text}`)
        }
        steps = next
        if (steps.length && !timer) timer = setInterval(render, 1000)
        if (!steps.length && timer) {
            clearInterval(timer)
            timer = undefined
        }
        render()
    }

    context.subscriptions.push({dispose: () => timer && clearInterval(timer)})
    return {update, log, output, item, seen, logged, steps: () => steps.map(s => s.text)}
}

module.exports = {createServerStatus}
