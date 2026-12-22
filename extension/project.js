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
const {workspace, Position, Range, Uri, WorkspaceEdit} = require('vscode')
const edit = require('./manifest-edit')
const {pathOf} = require('./uris')

const MANIFEST = 'wc3.bni'
/**
 * One person's own settings beside `wc3.bni`, out of the repository: a
 * section it has replaces `wc3.bni`'s whole (`server/src/project.rs`).
 */
const LOCAL = 'wc3.local.bni'
/** What a new one begins with. */
const LOCAL_HEAD = `// My own settings of this project, kept out of the repository (.gitignore).
// A section here replaces the same section of ${MANIFEST} whole.
`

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

const localOf = manifest => path.join(path.dirname(manifest), LOCAL)

/** Is it `wc3.bni` or `wc3.local.bni`? @param {string} file */
const isSettings = file => [MANIFEST, LOCAL].includes(path.basename(file))

/** A file's text: the open document's, saved or not, else the disk's; '' when there's none. */
function textOf(file) {
    const open = workspace.textDocuments.find(d => d.uri.scheme === 'file' && pathOf(d.uri) === file)
    if (open && !open.isClosed) return open.getText()
    try {
        return fs.readFileSync(file, 'utf8')
    } catch {
        return ''
    }
}

/** The project's settings as they're in force, its two files as one text: to read (`edit.get`). @param {string} manifest */
const settingsText = manifest => edit.inForce(textOf(manifest), textOf(localOf(manifest)))

/** The file a setting of `section` is written in: `wc3.local.bni` when it has the section, else `wc3.bni`. @param {string} manifest @param {string} section */
const fileFor = (manifest, section) => edit.parse(textOf(localOf(manifest))).some(s => s.line >= 0 && s.name === section) ? localOf(manifest) : manifest

/** `file` (one of the two) given the text `after` and saved; `wc3.local.bni` made when there's none, and left out of the repository. */
async function writeSettings(file, after) {
    if (!fs.existsSync(file)) {
        fs.writeFileSync(file, after)
        ignore(path.dirname(file), [LOCAL])
        return
    }
    const doc = await workspace.openTextDocument(Uri.file(file))
    await applyText(doc, after)
    await doc.save()
}

/**
 * `.gitignore` made, or the lines it lacks added to it (one it has, by
 * its text, left as it is).
 */
function ignore(project, lines) {
    const file = path.join(project, '.gitignore')
    const was = fs.existsSync(file) ? fs.readFileSync(file, 'utf8') : ''
    const has = new Set(was.split(/\r?\n/).map(l => l.trim()))
    const add = lines.filter(l => !has.has(l))
    if (!add.length && fs.existsSync(file)) return
    fs.writeFileSync(file, was + (was && !was.endsWith('\n') ? '\n' : '') + add.map(l => l + '\n').join(''))
}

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
    const e = new WorkspaceEdit()
    if (!addText(e, doc, after)) return true
    return workspace.applyEdit(e)
}

/**
 * `doc`'s text made `after` by its lines that changed, added to edit `e`
 * (several documents, one edit: one undo). False when nothing changes.
 */
function addText(e, doc, after) {
    const before = doc.getText()
    if (before === after) return false
    const nl = before.includes('\r\n') ? '\r\n' : '\n'
    const {start, end, lines} = edit.lineDiff(before, after)
    // The line ends alone: the document's stay.
    if (start === end && !lines.length) return false
    const count = doc.lineCount
    if (start >= count) e.insert(doc.uri, doc.lineAt(count - 1).range.end, nl + lines.join(nl))
    else if (end < count) e.replace(doc.uri, new Range(new Position(start, 0), new Position(end, 0)), lines.map(l => l + nl).join(''))
    else if (!lines.length && start > 0) e.delete(doc.uri, new Range(doc.lineAt(start - 1).range.end, doc.lineAt(count - 1).range.end))
    else e.replace(doc.uri, new Range(new Position(start, 0), doc.lineAt(count - 1).range.end), lines.join(nl))
    return true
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
        // The site it asks (an asset of a map's): the one set here.
        const site = workspace.getConfiguration('wc3').get('warraft.url')
        const child = spawn(binary, args, {cwd: o.cwd, env: site ? {...process.env, WARRAFT_URL: site} : process.env})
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

module.exports = {MANIFEST, LOCAL, LOCAL_HEAD, localOf, isSettings, textOf, settingsText, fileFor, writeSettings, ignore, manifestOf, manifests, relative, saveFiles, applyText, addText, runWc3}
