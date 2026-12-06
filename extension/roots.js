'use strict'

/**
 * A project's map roots (`[map] root=` in its `wc3.bni`) changed in its
 * text: a root added after the others, a map's root given a folder in its
 * place or over it. Paths relative to the project's folder, quoted when
 * they need it (as a JASS string).
 */

const fs = require('fs')
const path = require('path')

const value = (project, root) => {
    const rel = path.relative(project, root).split(path.sep).join('/') || '.'
    return /^[\w./-]+$/.test(rel) ? rel : `"${rel.replace(/\\/g, '\\\\').replace(/"/g, '\\"')}"`
}

/** The `[map]` section's lines: its header's index and where it ends. */
function section(lines) {
    const header = lines.findIndex(l => /^\s*\[map\]\s*$/i.test(l))
    if (header < 0) return null
    let end = lines.findIndex((l, i) => i > header && /^\s*\[/.test(l))
    if (end < 0) end = lines.length
    return {header, end}
}

/** A `root=` line's path, resolved against the project's folder. */
function rootOf(project, line) {
    const m = /^\s*root\s*=\s*(.*?)\s*$/i.exec(line)
    if (!m) return null
    let v = m[1]
    if (v.startsWith('"') && v.endsWith('"')) v = v.slice(1, -1).replace(/\\(.)/g, '$1')
    return path.resolve(project, v)
}

/** Adds `root` (a folder or a map) as the project's last root. */
function addRoot(project, root) {
    const manifest = path.join(project, 'wc3.bni')
    const text = fs.existsSync(manifest) ? fs.readFileSync(manifest, 'utf8') : ''
    const lines = text.split(/\r?\n/)
    const s = section(lines)
    if (!s) {
        const sep = text === '' || text.endsWith('\n\n') ? '' : text.endsWith('\n') ? '\n' : '\n\n'
        fs.writeFileSync(manifest, `${text}${sep}[map]\nroot=${value(project, root)}\n`)
        return
    }
    let at = s.header + 1
    for (let i = s.header + 1; i < s.end; i++) if (rootOf(project, lines[i])) at = i + 1
    lines.splice(at, 0, `root=${value(project, root)}`)
    fs.writeFileSync(manifest, lines.join('\n'))
}

/** The `[map]` roots in order: each line's index and path. */
function rootLines(project, lines) {
    const s = section(lines)
    if (!s) return []
    const out = []
    for (let i = s.header + 1; i < s.end; i++) {
        const r = rootOf(project, lines[i])
        if (r) out.push({line: i, root: r})
    }
    return out
}

const same = (a, b) => path.resolve(a).toLowerCase() === path.resolve(b).toLowerCase()
const isMap = p => /\.w3[xm]$/i.test(p)

/**
 * The folder root over the map `map`: the first `root=` after its own that
 * is a folder (a file root, a `(listfile)`, between them passed over), if
 * any.
 */
function folderOver(project, map) {
    const manifest = path.join(project, 'wc3.bni')
    if (!fs.existsSync(manifest)) return null
    const roots = rootLines(project, fs.readFileSync(manifest, 'utf8').split(/\r?\n/))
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
    const manifest = path.join(project, 'wc3.bni')
    if (!fs.existsSync(manifest)) return null
    const lines = fs.readFileSync(manifest, 'utf8').split(/\r?\n/)
    const roots = rootLines(project, lines)
    let i = roots.findIndex(r => same(r.root, map))
    if (i < 0) return null
    while (roots[i + 1] && !isMap(roots[i + 1].root) && fs.existsSync(roots[i + 1].root) && fs.statSync(roots[i + 1].root).isFile()) i++
    const folder = path.join(project, 'root')
    lines.splice(roots[i].line + 1, 0, `root=${value(project, folder)}`)
    fs.writeFileSync(manifest, lines.join('\n'))
    fs.mkdirSync(folder, {recursive: true})
    return folder
}

/**
 * The map `map`, a root of the project, given `folder` as a root: in its
 * place (`keep` false), or right over it (the map kept under it, for what
 * the folder hasn't). False when the map isn't one of its roots.
 */
function folderForMap(project, map, folder, keep) {
    const manifest = path.join(project, 'wc3.bni')
    if (!fs.existsSync(manifest)) return false
    const lines = fs.readFileSync(manifest, 'utf8').split(/\r?\n/)
    const s = section(lines)
    if (!s) return false
    const i = lines.findIndex((l, i) => i > s.header && i < s.end && rootOf(project, l) && same(rootOf(project, l), map))
    if (i < 0) return false
    // A root already (the folder over it): the map's line kept or taken away.
    if (lines.some((l, j) => j > s.header && j < s.end && rootOf(project, l) && same(rootOf(project, l), folder))) {
        if (!keep) lines.splice(i, 1)
        fs.writeFileSync(manifest, lines.join('\n'))
        return true
    }
    const line = `root=${value(project, folder)}`
    if (keep) lines.splice(i + 1, 0, line)
    else lines[i] = line
    fs.writeFileSync(manifest, lines.join('\n'))
    return true
}

/** The map's `(listfile)` root: a file root of that name right over it, before any folder root. */
function listfileOver(project, map) {
    const manifest = path.join(project, 'wc3.bni')
    if (!fs.existsSync(manifest)) return null
    const roots = rootLines(project, fs.readFileSync(manifest, 'utf8').split(/\r?\n/))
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
    const manifest = path.join(project, 'wc3.bni')
    if (!fs.existsSync(manifest)) return
    const lines = fs.readFileSync(manifest, 'utf8').split(/\r?\n/)
    const r = rootLines(project, lines).find(r => same(r.root, root))
    if (!r) return
    lines.splice(r.line, 1)
    fs.writeFileSync(manifest, lines.join('\n'))
}

module.exports = {addRoot, dropRoot, listfileOver, folderFor, folderForMap, folderOver, rootOf}
