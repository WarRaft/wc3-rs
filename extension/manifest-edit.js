'use strict'

/**
 * `wc3.bni`'s text read and changed a setting at a time, the rest of it
 * (comments, order, blank lines) as it is: what the Project Settings page
 * and Test Map's game folder write. The text stays the one truth: these
 * make a new text, the caller puts it into the document.
 *
 * A section is `[name]` on a line of its own; a setting `key=value`; `//`
 * a comment line. A value is written as it is, or quoted as a JASS string
 * (`value`) when it has anything but letters, digits and `_ . / : -`.
 */

/** A value as `wc3.bni` writes it: as it is, or quoted as a JASS string. */
const value = v => /^[\w./:-]+$/.test(v) ? v : `"${v.replace(/\\/g, '\\\\').replace(/"/g, '\\"')}"`

/** A value as written, read back: a JASS string unquoted, else trimmed. */
function unvalue(raw) {
    const t = raw.trim()
    const m = /^"((?:[^"\\]|\\.)*)"$/.exec(t)
    if (!m) return t
    return m[1].replace(/\\(.)/g, (_, c) => ({n: '\n', r: '\r', t: '\t'})[c] ?? c)
}

/**
 * The sections of `text`, in order: each its name, the line of its header
 * (0-based; -1 for what's before any), the line after its last setting,
 * and its settings (key, raw value, line).
 * @returns {{name: string, line: number, end: number, items: {key: string, raw: string, line: number}[]}[]}
 */
function parse(text) {
    const lines = text.split(/\r?\n/)
    const sections = [{name: '', line: -1, end: 0, items: []}]
    lines.forEach((l, i) => {
        const t = l.trim()
        if (!t || t.startsWith('//')) return
        const head = /^\[([^\]]*)\]/.exec(t)
        if (head) {
            sections.push({name: head[1].trim(), line: i, end: i + 1, items: []})
            return
        }
        const eq = t.indexOf('=')
        if (eq < 0) return
        const s = sections[sections.length - 1]
        s.items.push({key: t.slice(0, eq).trim(), raw: t.slice(eq + 1), line: i})
        s.end = i + 1
    })
    return sections.slice(1).concat(sections[0].items.length ? [sections[0]] : [])
}

/** The `index`th section named `name` (`[build]`s are several). */
function sectionOf(text, name, index = 0) {
    return parse(text).filter(s => s.name === name)[index]
}

/** The raw values of `key` in the `index`th `[section]`, in order. */
function get(text, section, key, index = 0) {
    const s = sectionOf(text, section, index)
    return s ? s.items.filter(i => i.key === key).map(i => i.raw.trim()) : []
}

/** The line ending `text` uses. */
const eol = text => (text.includes('\r\n') ? '\r\n' : '\n')

/**
 * `text` with `key` in the `index`th `[section]` set to `raws` (each
 * written as it is: `value` it first), a line each: the lines it has
 * replaced in place, more added after them (or after the section's last
 * setting), fewer removed; none: the key gone. The section is added at
 * the end when it isn't there (and something is set).
 */
function set(text, section, key, raws, index = 0) {
    const nl = eol(text)
    const lines = text.split(/\r?\n/)
    const s = sectionOf(text, section, index)
    if (!s) {
        if (!raws.length) return text
        const body = raws.map(r => `${key}=${r}`)
        const tail = lines.length && lines[lines.length - 1] === '' ? lines.slice(0, -1) : lines
        const gap = tail.length && tail[tail.length - 1].trim() !== '' ? [''] : []
        return [...tail, ...gap, `[${section}]`, ...body, ''].join(nl)
    }
    const at = s.items.filter(i => i.key === key).map(i => i.line)
    const out = []
    let k = 0
    const after = at.length ? at[at.length - 1] : s.end - 1
    lines.forEach((l, i) => {
        if (at.includes(i)) {
            if (k < raws.length) out.push(`${l.slice(0, l.length - l.trimStart().length)}${key}=${raws[k++]}`)
        } else out.push(l)
        if (i === after) while (k < raws.length) out.push(`${key}=${raws[k++]}`)
    })
    return out.join(nl)
}

/** `text` with another `[section]` at its end, its settings `items` ([key, raw] pairs). */
function addSection(text, section, items) {
    const nl = eol(text)
    const lines = text.split(/\r?\n/)
    const tail = lines.length && lines[lines.length - 1] === '' ? lines.slice(0, -1) : lines
    const gap = tail.length && tail[tail.length - 1].trim() !== '' ? [''] : []
    return [...tail, ...gap, `[${section}]`, ...items.map(([k, r]) => `${k}=${r}`), ''].join(nl)
}

/**
 * `text` without the `index`th `[section]`: its header and settings, and
 * the comments and blank lines between them (not those above it).
 */
function removeSection(text, section, index = 0) {
    const nl = eol(text)
    const s = sectionOf(text, section, index)
    if (!s) return text
    const lines = text.split(/\r?\n/)
    return [...lines.slice(0, s.line), ...lines.slice(s.end)].join(nl)
}

/**
 * The settings in force (`project.rs`'s `in_force`): `main` (`wc3.bni`'s
 * text) with the sections `local` (`wc3.local.bni`'s) has taken out, each
 * whole, and `local` after it. To read, not to write.
 */
function inForce(main, local) {
    const replaced = new Set(parse(local).filter(s => s.line >= 0).map(s => s.name))
    if (!replaced.size) return main
    let skip = false
    const kept = main.split(/\r?\n/).filter(l => {
        const t = l.trim()
        const head = /^\[([^\]]*)\]/.exec(t)
        if (head) skip = replaced.has(head[1].trim())
        return !skip || !t || t.startsWith('//')
    })
    return [...kept, ...local.split(/\r?\n/)].join('\n')
}

/**
 * The smallest edit from `before` to `after`: the first line that
 * differs, the line after the last that differs (in `before`), and the
 * lines in their place: so a cursor elsewhere stays where it is.
 */
function lineDiff(before, after) {
    const a = before.split(/\r?\n/)
    const b = after.split(/\r?\n/)
    let start = 0
    while (start < a.length && start < b.length && a[start] === b[start]) start++
    let ea = a.length
    let eb = b.length
    while (ea > start && eb > start && a[ea - 1] === b[eb - 1]) {
        ea--
        eb--
    }
    return {start, end: ea, lines: b.slice(start, eb)}
}

module.exports = {value, unvalue, parse, get, set, addSection, removeSection, inForce, lineDiff}
