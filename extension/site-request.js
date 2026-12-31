'use strict'

/**
 * A request to the site: `send({method, url, headers, body, file,
 * progress, said})` → `{status, message, headers, body}`.
 *
 * VS Code puts its own network under an extension's `https` (its proxy
 * and certificates, asked of its main process), and that may never answer:
 * no connection, no error (seen 2026-12-31 in a window long open, the same
 * request outside it 0.2 s). So one not connected in `CONNECT` ms is given
 * up and made, as all after it, by a process of our own (this file run by
 * VS Code's Node, the request on its input: the token isn't in its
 * arguments). One with nothing coming or going for `IDLE` ms is an error.
 */

const fs = require('fs')
const http = require('http')
const https = require('https')

const CONNECT = 6000
const IDLE = 60000

/** Not connected in time. */
class NotConnected extends Error {}

/** Made here, by whatever `https` is; `connect`: ms to connect in (0: `IDLE`'s). */
function direct({method, url, headers, body, file, progress}, connect) {
    return new Promise((resolve, reject) => {
        const req = (url.startsWith('https:') ? https : http).request(url, {method, headers})
        let timer
        const wait = (ms, error) => {
            clearTimeout(timer)
            timer = setTimeout(() => {
                reject(error)
                req.destroy()
            }, ms)
        }
        const alive = () => wait(IDLE, new Error(`nothing from ${new URL(url).host} for ${IDLE / 1000} s`))
        const fail = e => {
            clearTimeout(timer)
            reject(e)
        }
        if (connect) wait(connect, new NotConnected('not connected'))
        else alive()
        req.on('error', fail)
        req.on('socket', socket => {
            if (socket.connecting) socket.once('connect', alive)
            else alive()
        })
        req.on('response', res => {
            alive()
            const chunks = []
            res.on('data', d => {
                alive()
                chunks.push(d)
            })
            res.on('error', fail)
            res.on('end', () => {
                clearTimeout(timer)
                resolve({status: res.statusCode, message: res.statusMessage ?? '', headers: res.headers, body: Buffer.concat(chunks)})
            })
        })
        if (!file) return req.end(body ?? undefined)
        let sent = 0
        const stream = fs.createReadStream(file)
        stream.on('data', d => {
            // (Read ahead before it's connected: that isn't it sent.)
            if (req.socket && !req.socket.connecting) alive()
            sent += d.length
            progress?.(sent)
        })
        stream.on('error', e => req.destroy(e))
        stream.pipe(req)
    })
}

/** Made by a process of our own. */
function apart({method, url, headers, body, file, progress}) {
    const {spawn} = require('child_process')
    return new Promise((resolve, reject) => {
        const child = spawn(process.execPath, [__filename], {env: {...process.env, ELECTRON_RUN_AS_NODE: '1', NODE_OPTIONS: ''}, stdio: ['pipe', 'pipe', 'pipe'], windowsHide: true})
        const chunks = []
        let said = ''
        child.stdout.on('data', d => chunks.push(d))
        child.stderr.on('data', d => {
            said += d
            // (Its lines: how much is sent; else what went wrong.)
            const sent = /(?:^|\n)sent (\d+)\n(?!.*sent \d+\n)/s.exec(said)
            if (sent) progress?.(Number(sent[1]))
        })
        child.on('error', reject)
        child.stdin.on('error', () => {})
        child.on('close', code => {
            const all = Buffer.concat(chunks)
            const at = all.indexOf(10)
            if (code !== 0 || at < 0) return reject(new Error(said.replace(/sent \d+\n/g, '').trim() || `the request's process ended (${code})`))
            resolve({...JSON.parse(all.subarray(0, at).toString('utf8')), body: all.subarray(at + 1)})
        })
        child.stdin.end(JSON.stringify({method, url, headers, body: body ? body.toString('base64') : null, file: file ?? null}))
    })
}

/** VS Code's network didn't answer once: not asked again. */
let stuck = false

async function send(what) {
    if (!stuck) {
        try {
            return await direct(what, CONNECT)
        } catch (e) {
            if (!(e instanceof NotConnected)) throw e
            stuck = true
            what.said?.(`VS Code's network gave no connection in ${CONNECT / 1000} s: going past it`)
        }
    }
    return apart(what)
}

if (require.main === module) {
    // The process of our own (`apart`): the request in, the answer out.
    let input = ''
    process.stdin.on('data', d => (input += d))
    process.stdin.on('end', () => {
        const what = JSON.parse(input)
        direct({...what, body: what.body ? Buffer.from(what.body, 'base64') : null, progress: n => process.stderr.write(`sent ${n}\n`)}, 0).then(({body, ...head}) => {
            process.stdout.write(`${JSON.stringify(head)}\n`)
            process.stdout.end(body)
        }, e => {
            process.stderr.write(`${e.message}\n`)
            process.exitCode = 1
        })
    })
}

module.exports = {send}
