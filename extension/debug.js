// The game started from the editor: its output in a terminal of its own
// (`startGame`), and the debugger of the map's code on wc3-run's VM (the
// debug type `wc3`): a Debug Adapter Protocol adapter in the extension,
// talking to wc3-run over TCP (`WC3RUN_DEBUG=<port>`, wc3-run's
// src/jass/debug.rs: one JSON object a line each way).

const vscode = require('vscode')
const net = require('net')
const path = require('path')
const fs = require('fs')
const {runWc3, saveFiles} = require('./project')

/**
 * The map built and copied in, not started (`wc3 test --no-start`): what
 * starts the game, or the errors.
 *
 * @param {string} binary `wc3`
 * @param {string} root the project's folder
 * @param {(text: string) => void} log
 * @param {string} [name] the `[test]`; else the default one
 * @returns {Promise<{code: number, launch?: {done: string, program: string, args: string[], cwd: string}, err: string}>}
 */
function prepare(binary, root, log, name) {
    const args = ['test', '--project', root, '--no-start', ...(name ? [name] : [])]
    log(`> wc3 ${args.join(' ')}\n`)
    return runWc3(binary, args, {cwd: root, err: log}).then(({code, out, err}) => {
        if (code !== 0) return {code, err}
        try {
            const launch = JSON.parse(out.trim().split('\n').pop())
            log(`${launch.done}\n`)
            return {code, launch, err}
        } catch (e) {
            return {code: -1, err: `wc3 test --no-start: ${e.message}: ${out}`}
        }
    })
}

/** The runs of the game, by number: each a task of its own (two may play at once). */
let runs = 0
/** The terminals of games that ended failing: closed as the next one starts. @type {Set<vscode.Terminal>} */
const failed = new Set()

/**
 * The game started in a terminal ("Warcraft III"): its output (wc3-run's
 * log) there, closing it ends the game. A task, as its terminal stays
 * when the game fails (a plain one goes at once, its log with it): then
 * said, with the log to copy. One that ended well closes.
 *
 * @param {{program: string, args: string[], cwd: string}} launch
 * @param {Record<string, string>} [env]
 * @returns {Promise<{stop(): void, ended: Promise<number | undefined>}>} `ended`: its code (none: stopped)
 */
async function startGame(launch, env = {}) {
    const name = 'Warcraft III'
    for (const t of failed) t.dispose()
    failed.clear()
    // (A panic of wc3-run's says where it came from.)
    const process = new vscode.ProcessExecution(launch.program, launch.args, {cwd: launch.cwd, env: {RUST_BACKTRACE: '1', ...env}})
    const task = new vscode.Task({type: 'wc3-game', run: ++runs}, vscode.TaskScope.Workspace, name, 'WC3', process, [])
    task.presentationOptions = {reveal: vscode.TaskRevealKind.Always, panel: vscode.TaskPanelKind.New, focus: false, echo: true, showReuseMessage: false}
    const before = new Set(vscode.window.terminals)
    /** @type {vscode.TaskExecution | undefined} */
    let execution
    /** @type {vscode.Terminal | undefined} */
    let terminal
    const mine = () => terminal ??= vscode.window.terminals.find(t => !before.has(t) && t.name.includes(name))
    const ended = new Promise(resolve => {
        const own = e => e.execution === execution || e.execution.task.definition.type === 'wc3-game' && e.execution.task.definition.run === task.definition.run
        const listening = [
            vscode.tasks.onDidStartTaskProcess(e => { if (own(e)) mine() }),
            vscode.tasks.onDidEndTaskProcess(e => { if (own(e)) done(e.exitCode) }),
            // (One that didn't start has no process to end.)
            vscode.tasks.onDidEndTask(e => { if (own(e)) setTimeout(() => done(undefined), 500) }),
        ]
        const done = code => {
            for (const l of listening.splice(0)) l.dispose()
            resolve(code)
        }
    })
    execution = await vscode.tasks.executeTask(task)
    ended.then(async code => {
        const shown = mine()
        if (!shown || !vscode.window.terminals.includes(shown)) return
        if (!code) return shown.dispose()
        failed.add(shown)
        const go = await vscode.window.showErrorMessage(`WC3: the game stopped with code ${code}. What it said is in the terminal "${name}".`, 'Copy Log')
        if (!go || !vscode.window.terminals.includes(shown)) return
        shown.show()
        for (const c of ['selectAll', 'copySelection', 'clearSelection']) await vscode.commands.executeCommand(`workbench.action.terminal.${c}`)
    })
    return {stop: () => execution?.terminate(), ended}
}

/**
 * The adapter of one debug session: the map built, the game started with
 * `WC3RUN_DEBUG`, the game's VM told the breakpoints; where it stops shown.
 */
class Adapter {
    /**
     * @param {string} binary
     * @param {(arg: any, title: string) => Promise<string | undefined>} pickManifest
     * @param {vscode.OutputChannel} output
     */
    constructor(binary, pickManifest, output) {
        this.binary = binary
        this.pickManifest = pickManifest
        this.output = output
        this.emitter = new vscode.EventEmitter()
        this.onDidSendMessage = this.emitter.event
        this.seq = 1
        /** @type {Map<string, number[]>} the editor's breakpoints by path */
        this.breakpoints = new Map()
        this.configured = false
        /** @type {net.Socket | null} */
        this.game = null
        /** @type {any[]} the frames where it stopped */
        this.frames = []
        this.root = ''
        this.buffer = ''
        this.disposables = []
    }

    send(message) {
        this.emitter.fire({seq: this.seq++, ...message})
    }

    respond(request, body = {}, error) {
        this.send({type: 'response', request_seq: request.seq, command: request.command, success: !error, message: error, body})
    }

    event(event, body = {}) {
        this.send({type: 'event', event, body})
    }

    /** To the game, if it's there. */
    tell(cmd) {
        if (this.game) this.game.write(JSON.stringify(cmd) + '\n')
    }

    tellBreakpoints() {
        for (const [file, lines] of this.breakpoints) this.tell({cmd: 'breakpoints', file, lines})
        if (this.configured) this.tell({cmd: 'configured'})
    }

    /** A function's file (the build's name of it) as a path. */
    pathOf(file) {
        if (!file) return undefined
        return path.isAbsolute(file) ? file : path.join(this.root, file)
    }

    async handleMessage(request) {
        try {
            await this.handle(request)
        } catch (e) {
            this.respond(request, {}, e.message)
        }
    }

    async handle(r) {
        const a = r.arguments || {}
        switch (r.command) {
        case 'initialize':
            this.respond(r, {supportsConfigurationDoneRequest: true, supportsTerminateRequest: true})
            this.event('initialized')
            return
        case 'launch':
            return this.launch(r, a)
        case 'setBreakpoints': {
            const file = a.source.path
            const lines = (a.breakpoints || []).map(b => b.line)
            this.breakpoints.set(file, lines)
            this.tell({cmd: 'breakpoints', file, lines})
            this.respond(r, {breakpoints: lines.map(line => ({verified: true, line}))})
            return
        }
        case 'configurationDone':
            this.configured = true
            this.tell({cmd: 'configured'})
            this.respond(r)
            return
        case 'threads':
            this.respond(r, {threads: [{id: 1, name: 'JASS'}]})
            return
        case 'stackTrace':
            this.respond(r, {
                stackFrames: this.frames.map((f, id) => {
                    const p = this.pathOf(f.file)
                    return {id, name: f.function, line: f.line, column: 1, source: p ? {name: path.basename(p), path: p} : undefined}
                }),
                totalFrames: this.frames.length,
            })
            return
        case 'scopes':
            this.respond(r, {scopes: [{name: 'Locals', variablesReference: a.frameId + 1, expensive: false}]})
            return
        case 'variables': {
            const f = this.frames[a.variablesReference - 1]
            this.respond(r, {variables: (f?.vars || []).map(v => ({name: v.name, value: v.value, type: v.type, variablesReference: 0}))})
            return
        }
        case 'continue':
            this.tell({cmd: 'continue'})
            this.respond(r, {allThreadsContinued: true})
            return
        case 'next':
        case 'stepIn':
        case 'stepOut':
        case 'pause':
            this.tell({cmd: r.command})
            this.respond(r)
            return
        case 'terminate':
        case 'disconnect':
            this.respond(r)
            this.dispose()
            return
        default:
            this.respond(r, {}, `${r.command}: not supported`)
        }
    }

    async launch(r, a) {
        const manifest = a.project ? path.join(a.project, 'wc3.bni') : await this.pickManifest(undefined, 'Debug the map of which project?')
        if (!manifest || !fs.existsSync(manifest)) return this.respond(r, {}, 'no wc3.bni (the launch configuration\'s "project")')
        this.root = path.dirname(manifest)
        await saveFiles(this.root)
        const log = text => this.event('output', {category: 'console', output: text})
        const server = net.createServer(socket => {
            if (this.game) return socket.destroy()
            this.game = socket
            socket.setEncoding('utf8')
            socket.on('data', d => this.received(d))
            socket.on('close', () => { this.game = null })
            this.tellBreakpoints()
        })
        this.disposables.push({dispose: () => server.close()})
        await new Promise(resolve => server.listen(0, '127.0.0.1', resolve))
        const port = /** @type {net.AddressInfo} */ (server.address()).port
        const prepared = await prepare(this.binary, this.root, log, a.test)
        if (prepared.code !== 0) {
            const first = /^error: (.*)$/m.exec(prepared.err)?.[1] ?? prepared.err.trim()
            return this.respond(r, {}, `Test Map: ${first}`)
        }
        this.running = await startGame(prepared.launch, {WC3RUN_DEBUG: String(port)})
        this.running.ended.then(() => this.event('terminated'))
        this.respond(r)
    }

    /** The game's lines. */
    received(data) {
        this.buffer += data
        let at
        while ((at = this.buffer.indexOf('\n')) >= 0) {
            const line = this.buffer.slice(0, at)
            this.buffer = this.buffer.slice(at + 1)
            let m
            try { m = JSON.parse(line) } catch { continue }
            if (m.event === 'stopped') {
                this.frames = m.frames || []
                this.event('stopped', {reason: m.reason, threadId: 1, allThreadsStopped: true})
            } else if (m.event === 'continued') {
                this.frames = []
                this.event('continued', {threadId: 1, allThreadsContinued: true})
            }
        }
    }

    dispose() {
        this.game?.destroy()
        this.game = null
        this.running?.stop()
        this.running = undefined
        for (const d of this.disposables.splice(0)) d.dispose()
    }
}

/**
 * The debug type `wc3`: F5 with no launch.json debugs the map of the
 * active file's project.
 *
 * @param {string} binary
 * @param {(arg: any, title: string) => Promise<string | undefined>} pickManifest
 * @param {vscode.OutputChannel} output
 */
function registerDebugger(binary, pickManifest, output) {
    return [
        vscode.debug.registerDebugAdapterDescriptorFactory('wc3', {
            createDebugAdapterDescriptor: () => new vscode.DebugAdapterInlineImplementation(new Adapter(binary, pickManifest, output)),
        }),
        vscode.debug.registerDebugConfigurationProvider('wc3', {
            resolveDebugConfiguration(folder, config) {
                if (!config.type && !config.request) {
                    const lang = vscode.window.activeTextEditor?.document.languageId
                    if (lang && lang !== 'jass' && lang !== 'zinc') return config
                    return {type: 'wc3', request: 'launch', name: 'Debug the Map'}
                }
                return config
            },
        }),
    ]
}

module.exports = {prepare, startGame, registerDebugger}
