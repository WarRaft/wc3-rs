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

/**
 * The folder root right over the map `map` (the next `root=` after its
 * own, a folder: a project made of a map has `root/` there), if any.
 */
function folderOver(project, map) {
    const manifest = path.join(project, 'wc3.bni')
    if (!fs.existsSync(manifest)) return null
    const lines = fs.readFileSync(manifest, 'utf8').split(/\r?\n/)
    const s = section(lines)
    if (!s) return null
    const roots = lines.slice(s.header + 1, s.end).map(l => rootOf(project, l)).filter(Boolean)
    const i = roots.findIndex(r => path.resolve(r).toLowerCase() === path.resolve(map).toLowerCase())
    const next = i >= 0 ? roots[i + 1] : null
    return next && !/\.w3[xm]$/i.test(next) ? next : null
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
    const same = (a, b) => path.resolve(a).toLowerCase() === path.resolve(b).toLowerCase()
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

module.exports = {addRoot, folderForMap, folderOver, rootOf}
