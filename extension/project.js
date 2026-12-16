'use strict'

/**
 * A project (`wc3.bni`) as the whole extension asks about it: the one
 * place that finds a manifest, writes a path as a project's, saves its
 * files before something reads the disk, changes a document's text by the
 * smallest edit, and runs `wc3` once for an answer. The manifest's text is
 * `manifest-edit.js`'s, its roots `roots.js`'s, the disk's changes
 * `disk.js`'s; a `wc3` that stays (frames on stdio) is its owner's, the
 * frames `protocol.js`'s.
 */

const fs = require('fs')
const path = require('path')
const {spawn} = require('child_process')
const {workspace, Position, Range, WorkspaceEdit} = require('vscode')
const {lineDiff} = require('./manifest-edit')
const {pathOf} = require('./uris')

const MANIFEST = 'wc3.bni'

/** The `wc3.bni` of a file or folder: the nearest in it or above it. @param {string} start @returns {string | null} */
function manifestOf(start) {
    const folder = fs.statSync(start, {throwIfNoEntry: false})?.isDirectory()
    for (let dir = folder ? start : path.dirname(start); ; dir = path.dirname(dir)) {
        const manifest = path.join(dir, MANIFEST)
        if (fs.existsSync(manifest)) return manifest
        if (path.dirname(dir) === dir) return null
    }
}

/** The workspace's manifests (`most` at most, all without it). @param {number} [most] */
const manifests = most => workspace.findFiles(`**/${MANIFEST}`, '**/node_modules/**', most)

/**
 * A path as `wc3.bni` in `project` writes it: relative when it's inside
 * (`.` the project itself), with `/`; one outside as it is, or relative
 * too (`up`: `../maps/a.w3x`, a root's).
 */
function relative(project, file, up = false) {
    const rel = path.relative(project, file)
    const outside = rel.startsWith('..') || path.isAbsolute(rel)
    return (outside && !up ? file : rel || '.').split(path.sep).join('/')
}

/** The project's files open with changes saved: what's run next reads the disk. @param {string} root */
async function saveFiles(root) {
    for (const d of workspace.textDocuments) if (d.isDirty && d.uri.scheme === 'file' && pathOf(d.uri).startsWith(root + path.sep)) await d.save()
}

/** `doc`'s text made `after`, by the smallest edit (`lineDiff`): a cursor elsewhere stays. */
async function applyText(doc, after) {
    const before = doc.getText()
    if (before === after) return true
    const nl = before.includes('\r\n') ? '\r\n' : '\n'
    const {start, end, lines} = lineDiff(before, after)
    // The line ends alone: the document's stay.
    if (start === end && !lines.length) return true
    const count = doc.lineCount
    const e = new WorkspaceEdit()
    if (start >= count) e.insert(doc.uri, doc.lineAt(count - 1).range.end, nl + lines.join(nl))
    else if (end < count) e.replace(doc.uri, new Range(new Position(start, 0), new Position(end, 0)), lines.map(l => l + nl).join(''))
    else if (!lines.length && start > 0) e.delete(doc.uri, new Range(doc.lineAt(start - 1).range.end, doc.lineAt(count - 1).range.end))
    else e.replace(doc.uri, new Range(new Position(start, 0), doc.lineAt(count - 1).range.end), lines.join(nl))
    return workspace.applyEdit(e)
}

/**
 * `wc3` run to its end: its code (-1: it didn't start, `err` why) and
 * what it said. Never rejects.
 *
 * @param {string} binary
 * @param {string[]} args
 * @param {{cwd?: string, input?: string, out?: (text: string) => void, err?: (text: string) => void}} [o]
 *   `input`: its stdin; `out`, `err`: told as it says it.
 * @returns {Promise<{code: number, out: string, err: string}>}
 */
function runWc3(binary, args, o = {}) {
    return new Promise(resolve => {
        const child = spawn(binary, args, {cwd: o.cwd})
        const said = {out: '', err: ''}
        for (const [stream, to] of [[child.stdout, 'out'], [child.stderr, 'err']]) {
            stream.setEncoding('utf8')
            stream.on('data', text => {
                said[to] += text
                o[to]?.(text)
            })
        }
        child.on('error', e => resolve({code: -1, out: said.out, err: e.message}))
        child.on('close', code => resolve({code: code ?? -1, ...said}))
        child.stdin.on('error', () => {})
        child.stdin.end(o.input ?? '')
    })
}

module.exports = {MANIFEST, manifestOf, manifests, relative, saveFiles, applyText, runWc3}
