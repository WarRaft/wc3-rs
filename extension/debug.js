// The game started from the editor: its output in a terminal of its own
// (`startGame`), and the debugger of the map's code on wc3-run's VM (the
// debug type `wc3`): a Debug Adapter Protocol adapter in the extension,
// talking to wc3-run over TCP (`WC3RUN_DEBUG=<port>`, wc3-run's
// src/jass/debug.rs: one JSON object a line each way).

const vscode = require('vscode')
const net = require('net')
const path = require('path')
const fs = require('fs')
const {spawn} = require('child_process')

/**
 * The map built and copied in, not started (`wc3 test --no-start`): what
 * starts the game, or the errors.
 *
 * @param {string} binary `wc3`
 * @param {string} root the project's folder
 * @param {(text: string) => void} log
 * @returns {Promise<{code: number, launch?: {done: string, program: string, args: string[], cwd: string}, err: string}>}
 */
function prepare(binary, root, log) {
    const args = ['test', '--project', root, '--no-start']
    log(`> wc3 ${args.join(' ')}\n`)
    return new Promise(resolve => {
        const child = spawn(binary, args, {cwd: root})
        let out = ''
        let err = ''
        child.stdout.on('data', d => { out += d })
        child.stderr.on('data', d => { err += d; log(d.toString()) })
        child.on('error', e => resolve({code: -1, err: e.message}))
        child.on('close', code => {
            if (code !== 0) return resolve({code, err})
            try {
                const launch = JSON.parse(out.trim().split('\n').pop())
                log(`${launch.done}\n`)
                resolve({code, launch, err})
            } catch (e) {
                resolve({code: -1, err: `wc3 test --no-start: ${e.message}: ${out}`})
            }
        })
    })
}

/**
 * The game started in a terminal ("Warcraft III"): its output (wc3-run's
 * log) there, closing it ends the game.
 *
 * @param {{program: string, args: string[], cwd: string}} launch
 * @param {Record<string, string>} [env]
 */
function startGame(launch, env) {
    const terminal = vscode.window.createTerminal({
        name: 'Warcraft III',
        shellPath: launch.program,
        shellArgs: launch.args,
        cwd: launch.cwd,
        env,
        isTransient: true,
    })
    terminal.show(true)
    return terminal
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
     * @param {import('./frames').Frames} [frames] the game's frames' view
     */
    constructor(binary, pickManifest, output, frames) {
        this.frames = frames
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
        for (const d of vscode.workspace.textDocuments) if (d.isDirty && d.uri.scheme === 'file' && d.uri.fsPath.startsWith(this.root + path.sep)) await d.save()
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
        const prepared = await prepare(this.binary, this.root, log)
        if (prepared.code !== 0) {
            const first = /^error: (.*)$/m.exec(prepared.err)?.[1] ?? prepared.err.trim()
            return this.respond(r, {}, `Test Map: ${first}`)
        }
        const terminal = startGame(prepared.launch, {WC3RUN_DEBUG: String(port), ...await this.frames?.env()})
        this.terminal = terminal
        this.disposables.push(vscode.window.onDidCloseTerminal(t => {
            if (t === terminal) this.event('terminated')
        }))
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
        this.terminal?.dispose()
        this.terminal = undefined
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
 * @param {import('./frames').Frames} [frames]
 */
function registerDebugger(binary, pickManifest, output, frames) {
    return [
        vscode.debug.registerDebugAdapterDescriptorFactory('wc3', {
            createDebugAdapterDescriptor: () => new vscode.DebugAdapterInlineImplementation(new Adapter(binary, pickManifest, output, frames)),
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
