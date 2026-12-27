// Edit UI's page (ui-editor.js): the game's frames as a tree (a search,
// the shown ones only), the selected one's points, size, visibility and
// text (each change sent as it's made, `change` of a field), its
// textures (a backdrop's, a texture region's) and a sprite's model, and the code of the changes (JASS, FDF).
/* global acquireVsCodeApi, POINTS */
const vscode = acquireVsCodeApi()

/** @type {any[]} */
let frames = []
/** @type {Map<number, any>} */
let byId = new Map()
/** @type {Map<number, any[]>} */
let kids = new Map()
let selected = 0
const open = new Set()
let changed = new Set()
let codes = {jass: '', fdf: ''}
let lang = 'jass'
/** The form's frame and its state when drawn (not drawn again while it's the same). */
let formKey = ''

const el = (tag, attrs = {}, ...children) => {
    const e = document.createElement(tag)
    for (const [k, v] of Object.entries(attrs)) {
        if (k === 'class') e.className = v
        else if (k.startsWith('on')) e.addEventListener(k.slice(2), v)
        else if (v === true) e.setAttribute(k, '')
        else if (v !== false && v !== undefined && v !== null) e.setAttribute(k, v)
    }
    for (const c of children.flat()) if (c !== null && c !== undefined && c !== false) e.append(c.nodeType ? c : document.createTextNode(String(c)))
    return e
}

document.body.append(
    el('div', {class: 'ui-status', id: 'status'}, 'no game'),
    el('div', {class: 'ui-main'},
        el('div', {class: 'ui-tree-side'},
            el('div', {class: 'ui-search'},
                el('input', {id: 'search', type: 'search', placeholder: 'Name, class, text…', oninput: () => drawTree()}),
                el('label', {}, el('input', {id: 'shown', type: 'checkbox', onchange: () => drawTree()}), ' shown only')),
            el('div', {class: 'ui-tree', id: 'tree'})),
        el('div', {class: 'ui-side'},
            el('div', {class: 'ui-form', id: 'form'}, el('p', {class: 'ui-none'}, 'Select a frame here, or click one in the layers window.')),
            el('div', {class: 'ui-code'},
                el('div', {class: 'ui-code-bar'},
                    el('button', {id: 'jass', class: 'on', onclick: () => { lang = 'jass'; drawCode() }}, 'JASS'),
                    el('button', {id: 'fdf', onclick: () => { lang = 'fdf'; drawCode() }}, 'FDF'),
                    el('span', {class: 'ui-grow'}),
                    el('button', {id: 'copy', onclick: () => vscode.postMessage({type: 'copy', text: codes[lang]})}, 'Copy')),
                el('pre', {id: 'code'}, 'No changes yet.')))),
)

/** A frame's name, else how code finds it (an origin frame), else its class. */
const label = f => f.name || (f.origin ? `${f.origin.kind.replace('ORIGIN_FRAME_', '')} ${f.origin.index}` : '') || f.class || '?'
const isRegion = f => f.layer !== null && f.layer !== undefined
const round = v => Math.round(v * 100000) / 100000
const plain = t => t.replace(/\|c[0-9a-f]{8}/gi, '').replace(/\|r/gi, '')

function drawTree() {
    const q = document.getElementById('search').value.trim().toLowerCase()
    const shownOnly = document.getElementById('shown').checked
    // What matches, and its ancestors (shown open).
    const keep = new Set()
    const matches = f => (!shownOnly || f.visible) && (!q || [f.name, f.origin?.kind, f.class, f.text, f.model, ...f.textures.map(t => t.file)].some(s => s && s.toLowerCase().includes(q)))
    for (const f of frames) {
        if (!matches(f)) continue
        for (let a = f; a && !keep.has(a.id); a = byId.get(a.parent)) keep.add(a.id)
    }
    const tree = document.getElementById('tree')
    const scroll = tree.scrollTop
    const row = (f, depth) => {
        const children = (kids.get(f.id) || []).filter(c => keep.has(c.id))
        const opened = open.has(f.id) || (q && children.length > 0)
        const r = el('div', {class: `ui-row${f.id === selected ? ' sel' : ''}${f.visible ? '' : ' hidden'}${changed.has(f.id) ? ' changed' : ''}`, 'data-id': f.id, style: `padding-left:${depth * 14 + 4}px`, onclick: () => pick(f.id)},
            el('span', {class: `ui-twist${children.length ? '' : ' leaf'}`, onclick: e => { e.stopPropagation(); if (open.has(f.id)) open.delete(f.id); else open.add(f.id); drawTree() }}, children.length ? (opened ? '▾' : '▸') : ''),
            el('span', {class: 'ui-name'}, label(f)),
            f.name || f.origin ? el('span', {class: 'ui-dim'}, f.class) : null,
            f.text ? el('span', {class: 'ui-text'}, `"${plain(f.text).slice(0, 30)}"`) : null,
            isRegion(f) ? el('span', {class: 'ui-dim'}, ['BACKGROUND', 'BORDER', 'ARTWORK', 'OVERLAY', 'HIGHLIGHT'][f.layer]) : null,
            changed.has(f.id) ? el('span', {class: 'ui-mark'}, '●') : null)
        return [r, ...(opened ? children.flatMap(c => row(c, depth + 1)) : [])]
    }
    const tops = frames.filter(f => !byId.has(f.parent) && keep.has(f.id))
    tree.replaceChildren(...tops.flatMap(f => row(f, 0)))
    tree.scrollTop = scroll
}

function pick(id) {
    selected = id
    vscode.postMessage({type: 'select', id})
    drawTree()
    drawForm(true)
}

/** The selected frame shown: in the tree (its ancestors opened), scrolled to. */
function reveal(id) {
    for (let a = byId.get(byId.get(id)?.parent); a; a = byId.get(a.parent)) open.add(a.id)
    drawTree()
    document.querySelector(`.ui-row[data-id="${id}"]`)?.scrollIntoView({block: 'center'})
}

function set(change) {
    vscode.postMessage({type: 'set', id: selected, change})
}

/** The selected frame's points as the form has them. */
function formPoints() {
    return [...document.querySelectorAll('.ui-point')].map(r => {
        const v = name => r.querySelector(`[name=${name}]`).value
        const to = v('to')
        return to === 'abs' ? {point: v('point'), x: Number(v('x')), y: Number(v('y'))} : {point: v('point'), to: Number(to), toPoint: v('toPoint'), x: Number(v('x')), y: Number(v('y'))}
    })
}

/** The textures a frame's class has the game set. */
const TEXTURE_FIELDS = {CSimpleTexture: ['File'], CBackdropFrame: ['BackdropBackground', 'BackdropEdgeFile'], CSimpleButton: ['NormalTexture'], CCommandButton: ['NormalTexture']}

function drawForm(force = false) {
    const form = document.getElementById('form')
    const f = byId.get(selected)
    const key = f ? JSON.stringify([f.id, f.points, f.size, f.visible, f.text, f.textures, f.model, frames.length]) : ''
    // Not drawn again under the user's typing unless it changed.
    if (!force && key === formKey) return
    if (!force && form.contains(document.activeElement) && f && formKey.startsWith(`[${f.id},`)) return
    formKey = key
    if (!f) {
        form.replaceChildren(el('p', {class: 'ui-none'}, selected ? 'That frame is gone.' : 'Select a frame here, or click one in the layers window.'))
        return
    }
    const named = frames.filter(o => o.name && o.id !== f.id).sort((a, b) => a.name.localeCompare(b.name))
    const select = (name, options, value) => el('select', {name}, options.map(([v, t]) => el('option', {value: v, selected: String(v) === String(value)}, t)))
    const pointRow = p => {
        const targets = [['abs', '(the screen: absolute)'], ...named.map(o => [o.id, o.name])]
        if (p.to !== undefined && !named.some(o => o.id === p.to)) {
            const o = byId.get(p.to)
            targets.splice(1, 0, [p.to, o ? `${label(o)} 0x${p.to.toString(16)}` : `0x${p.to.toString(16)}`])
        }
        return el('div', {class: 'ui-point'},
            select('point', POINTS.map(x => [x, x]), p.point),
            select('to', targets, p.to ?? 'abs'),
            select('toPoint', POINTS.map(x => [x, x]), p.toPoint ?? 'TOPLEFT'),
            el('input', {name: 'x', type: 'number', step: '0.001', value: round(p.x)}),
            el('input', {name: 'y', type: 'number', step: '0.001', value: round(p.y)}),
            el('button', {title: 'Remove this point', onclick: e => { e.target.closest('.ui-point').remove(); set({points: formPoints()}) }}, '✕'))
    }
    const [l, b, r, t] = f.rect
    const texts = f.class === 'CTextFrame' || f.class === 'CSimpleFontString'
    const editable = TEXTURE_FIELDS[f.class] ?? []
    const sprite = f.class === 'CSpriteFrame'
    const points = el('div', {id: 'points', onchange: () => set({points: formPoints()})}, f.points.map(pointRow))
    form.replaceChildren(...[
        el('h2', {}, label(f), el('span', {class: 'ui-dim'}, ` ${f.class}${isRegion(f) ? ' (a region)' : f.simple ? ' (simple)' : ''} 0x${f.id.toString(16)}`)),
        f.name ? el('div', {class: 'ui-dim'}, `context ${f.context}`) : null,
        f.origin ? el('div', {class: 'ui-dim'}, `BlzGetOriginFrame(${f.origin.kind}, ${f.origin.index})`) : null,
        el('div', {class: 'ui-dim'}, `left ${round(l)}, bottom ${round(b)}, right ${round(r)}, top ${round(t)} (${round(r - l)} × ${round(t - b)})`),
        el('h3', {}, 'Points'),
        points,
        el('button', {onclick: () => { points.append(pointRow({point: 'CENTER', x: 0.4, y: 0.3})); set({points: formPoints()}) }}, '+ Point'),
        el('h3', {}, 'Size'),
        el('div', {class: 'ui-size', onchange: () => set({size: [Number(document.getElementById('w').value), Number(document.getElementById('h').value)]})},
            'width ', el('input', {id: 'w', type: 'number', step: '0.001', value: round(f.size?.[0] ?? 0)}),
            ' height ', el('input', {id: 'h', type: 'number', step: '0.001', value: round(f.size?.[1] ?? 0)}),
            el('span', {class: 'ui-dim'}, ' (0: by its points)')),
        isRegion(f) ? null : el('label', {class: 'ui-check'}, el('input', {type: 'checkbox', checked: f.visible, onchange: e => set({visible: e.target.checked})}), ' shown'),
        texts ? el('h3', {}, 'Text') : null,
        texts ? el('textarea', {id: 'text', rows: 3, onchange: e => set({text: e.target.value})}, f.text ?? '') : null,
        f.textures.length || f.model || editable.length || sprite ? el('h3', {}, 'Art') : null,
        // The textures the game sets (a file of its, `.blp` by itself;
        // empty: none), the others as they are.
        ...editable.map(field => el('label', {class: 'ui-file'}, el('span', {class: 'ui-dim'}, `${field} `),
            el('input', {class: 'ui-texture', 'data-field': field, 'data-drop': 'texture', type: 'text', placeholder: 'none', value: f.textures.find(x => x.field === field)?.file ?? '',
                onchange: e => set({textures: [{field, file: e.target.value.trim()}]})}))),
        ...f.textures.filter(x => !editable.includes(x.field)).map(x => el('div', {class: 'ui-file'}, el('span', {class: 'ui-dim'}, `${x.field} `), x.file)),
        // A sprite's model (the game reads its .mdx; empty: none).
        sprite ? el('label', {class: 'ui-file'}, el('span', {class: 'ui-dim'}, 'BackgroundArt '),
            el('input', {class: 'ui-texture', id: 'model', 'data-drop': 'model', type: 'text', placeholder: 'none', value: f.model ?? '', onchange: e => set({model: e.target.value.trim()})}))
            : f.model ? el('div', {class: 'ui-file'}, el('span', {class: 'ui-dim'}, 'BackgroundArt '), f.model) : null,
        changed.has(f.id) ? el('p', {}, el('button', {onclick: () => vscode.postMessage({type: 'revert', id: f.id})}, 'Undo this frame\'s changes')) : null,
    ].filter(Boolean))
}

function drawCode() {
    document.getElementById('jass').classList.toggle('on', lang === 'jass')
    document.getElementById('fdf').classList.toggle('on', lang === 'fdf')
    document.getElementById('code').textContent = codes[lang] || 'No changes yet.'
}

window.addEventListener('message', ({data: m}) => {
    switch (m.type) {
    case 'tree':
        frames = m.frames
        byId = new Map(frames.map(f => [f.id, f]))
        kids = new Map()
        for (const f of frames) {
            const p = byId.has(f.parent) ? f.parent : 0
            if (!kids.has(p)) kids.set(p, [])
            kids.get(p).push(f)
        }
        drawTree()
        drawForm()
        return
    case 'selected':
        selected = m.id
        reveal(m.id)
        drawForm(true)
        return
    case 'status':
        document.getElementById('status').textContent = m.text
        document.getElementById('status').classList.remove('error')
        return
    case 'error':
        document.getElementById('status').textContent = m.text
        document.getElementById('status').classList.add('error')
        formKey = ''
        drawForm(true)
        return
    case 'code':
        codes = {jass: m.jass, fdf: m.fdf}
        changed = new Set(m.changed)
        drawCode()
        drawTree()
        return
    }
})

vscode.postMessage({type: 'ready'})
