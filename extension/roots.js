'use strict'

/**
 * A project's map roots (`[map] root=` in its `wc3.bni`) changed in its
 * text: a root added after the others, a map's root given a folder in its
 * place or over it. Paths relative to the project's folder, quoted when
 * they need it (as a JASS string).
 */

const fs = require('fs')
const path = require('path')
const edit = require('./manifest-edit')
const {MANIFEST, relative, fileFor} = require('./project')

/** `root`'s line: its path from the project's folder. */
const rootLine = (project, root) => `root=${edit.value(relative(project, root, true))}`

/** The file with the project's roots: `wc3.local.bni` when it has a `[map]`, else `wc3.bni`. */
const mapFile = project => fileFor(path.join(project, MANIFEST), 'map')

/** The manifest's text, '' when there's none. */
const read = manifest => (fs.existsSync(manifest) ? fs.readFileSync(manifest, 'utf8') : '')

/** `text`'s lines changed by `change`, written with its own line ends. */
function rewrite(manifest, text, change) {
    const lines = text.split(/\r?\n/)
    change(lines)
    fs.writeFileSync(manifest, lines.join(text.includes('\r\n') ? '\r\n' : '\n'))
}

/** The `[map]` roots in order: each line's index and path. */
function rootLines(project, text) {
    const s = edit.parse(text).find(s => s.name === 'map')
    return (s?.items ?? []).filter(i => i.key === 'root').map(i => ({line: i.line, root: path.resolve(project, edit.unvalue(i.raw))}))
}

/** Adds `root` (a folder or a map) as the project's last root. */
function addRoot(project, root) {
    const manifest = mapFile(project)
    const text = read(manifest)
    const last = rootLines(project, text).at(-1)
    if (last) return rewrite(manifest, text, lines => lines.splice(last.line + 1, 0, rootLine(project, root)))
    fs.writeFileSync(manifest, edit.set(text, 'map', 'root', [edit.value(relative(project, root, true))]))
}

const same = (a, b) => path.resolve(a).toLowerCase() === path.resolve(b).toLowerCase()
const isMap = p => /\.w3[xm]$/i.test(p)

/**
 * The folder root over the map `map`: the first `root=` after its own that
 * is a folder (a file root, a `(listfile)`, between them passed over), if
 * any.
 */
function folderOver(project, map) {
    const manifest = mapFile(project)
    if (!fs.existsSync(manifest)) return null
    const roots = rootLines(project, read(manifest))
    const i = roots.findIndex(r => same(r.root, map))
    if (i < 0) return null
    const over = roots.slice(i + 1).find(r => !isMap(r.root) && !(fs.existsSync(r.root) && fs.statSync(r.root).isFile()))
    return over ? over.root : null
}

/**
 * The folder root a map's files are written into: `folderOver`, else
 * `root/` made and written as `root=root` right under the map (under the
 * file roots right over it: its `(listfile)`). Null when the map isn't one
 * of the project's roots.
 */
function folderFor(project, map) {
    const over = folderOver(project, map)
    if (over) {
        fs.mkdirSync(over, {recursive: true})
        return over
    }
    const manifest = mapFile(project)
    if (!fs.existsSync(manifest)) return null
    const text = read(manifest)
    const roots = rootLines(project, text)
    let i = roots.findIndex(r => same(r.root, map))
    if (i < 0) return null
    while (roots[i + 1] && !isMap(roots[i + 1].root) && fs.existsSync(roots[i + 1].root) && fs.statSync(roots[i + 1].root).isFile()) i++
    const folder = path.join(project, 'root')
    rewrite(manifest, text, lines => lines.splice(roots[i].line + 1, 0, rootLine(project, folder)))
    fs.mkdirSync(folder, {recursive: true})
    return folder
}

/**
 * The map `map`, a root of the project, given `folder` as a root: in its
 * place (`keep` false), or right over it (the map kept under it, for what
 * the folder hasn't). False when the map isn't one of its roots.
 */
function folderForMap(project, map, folder, keep) {
    const manifest = mapFile(project)
    const text = read(manifest)
    const roots = rootLines(project, text)
    const own = roots.find(r => same(r.root, map))
    if (!own) return false
    // A root already (the folder over it): the map's line kept or taken away.
    const there = roots.some(r => same(r.root, folder))
    if (there && keep) return true
    rewrite(manifest, text, lines => lines.splice(keep ? own.line + 1 : own.line, keep ? 0 : 1, ...(there ? [] : [rootLine(project, folder)])))
    return true
}

/** The map's `(listfile)` root: a file root of that name right over it, before any folder root. */
function listfileOver(project, map) {
    const manifest = mapFile(project)
    if (!fs.existsSync(manifest)) return null
    const roots = rootLines(project, read(manifest))
    const i = roots.findIndex(r => same(r.root, map))
    if (i < 0) return null
    for (const r of roots.slice(i + 1)) {
        if (isMap(r.root) || !(fs.existsSync(r.root) && fs.statSync(r.root).isFile())) return null
        if (path.basename(r.root).toLowerCase() === '(listfile)') return r.root
    }
    return null
}

/** The root `root`'s line taken out of `[map]`. */
function dropRoot(project, root) {
    const manifest = mapFile(project)
    const text = read(manifest)
    const r = rootLines(project, text).find(r => same(r.root, root))
    if (r) rewrite(manifest, text, lines => lines.splice(r.line, 1))
}

module.exports = {addRoot, dropRoot, listfileOver, folderFor, folderForMap, folderOver}
