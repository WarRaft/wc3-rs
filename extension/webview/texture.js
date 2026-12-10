// @ts-check
'use strict'

/**
 * The image viewer, a webview page (`images.js`).
 * The extension posts the decoded texture: the header, and every mip as
 * RGBA. Everything here is drawing: which mip, which channels, on what
 * background, how big; the pixel under the cursor; saving a mip as PNG
 * (encoded here by the canvas, written by the extension).
 *
 * A pathing map (`.wpm`) comes as a texture too, with its cells' flags
 * (`cells`, one byte per pixel) and their names (`flags`): the page shows
 * its picture, or one flag at a time (white where it's set), and names a
 * cell's flags under the cursor.
 *
 * As Icon shows, in the picture's place, every set's variants made from
 * it (`icons::preview`), and its own settings — the set it's made with
 * and the sets' parameters — to change: each change is a line of its
 * `.bni`, which the extension writes, and which the preview follows.
 *
 * Messages in: `{type: 'texture', size, texture}`, `{type: 'error', message}`,
 * `{type: 'icons', preview}`, `{type: 'view', view}` (the picture, its icons or
 * its cutout), `{type: 'cutoutSetup', models, settings}`, `{type: 'cutout',
 * width, height, rgba, ms, title}` or `{type: 'cutout', error}`.
 * Messages out: `{type: 'ready'}`, `{type: 'save', mip, png}`, `{type: 'convert'}`
 * (Convert Images… on this picture), `{type: 'cutoutSetup'}`, `{type: 'cutout',
 * cut}`, `{type: 'cutoutSave', cut}`, `{type: 'cutoutLeave'}` (Remove Background), `{type: 'icons'}` (the preview
 * asked), `{type: 'iconSetting', key, value}` (a line of the `.bni`;
 * an empty value takes it out).
 */

// @ts-ignore: provided by VS Code
const vscode = acquireVsCodeApi()

/** @typedef {{width: number, height: number, error: string, rgba: Uint8Array}} Mip */
/** @typedef {{error: string, version: string, encoding: string, alphaBits: number, width: number, height: number, mips: Mip[], cells: Uint8Array, flags: {bit: number, name: string}[]}} Texture */

const $ = (/** @type {string} */ id) => /** @type {HTMLElement} */ (document.getElementById(id))

const ZOOM_MIN = 1 / 32
const ZOOM_MAX = 64
const ZOOM_STEP = 1.25

/** What the page remembers across reloads of the same editor. */
// A picture opened anew starts in the zoom mode last chosen in any (fit or 1:1).
const state = Object.assign({mip: 0, channels: 'rgba', background: 'checker', zoom: document.body.dataset.zoom === '1' ? 1 : 'fit', flag: 0, view: 'picture'}, vscode.getState() || {})

/** Is the texture a pathing map: has it cells? */
function isPathing() {
    return !!texture && texture.cells && texture.cells.length > 0
}

/** @type {Texture | null} */
let texture = null

const canvas = /** @type {HTMLCanvasElement} */ ($('canvas'))
const ctx = /** @type {CanvasRenderingContext2D} */ (canvas.getContext('2d'))
const stage = $('stage')
const frame = $('frame')

/** Pixels per texel when the zoom is `fit`, else the zoom itself. */
function scale() {
    if (state.zoom !== 'fit') return state.zoom
    const mip = currentMip()
    if (!mip) return 1
    const style = getComputedStyle(stage)
    const pad = parseFloat(style.paddingLeft) + parseFloat(style.paddingRight)
    const w = (stage.clientWidth - pad) / mip.width
    const h = (stage.clientHeight - pad) / mip.height
    const fit = Math.min(w, h)
    // Small textures grow by whole steps so texels stay square.
    return fit >= 1 ? Math.max(1, Math.floor(fit)) : fit
}

function currentMip() {
    return texture?.mips[state.mip] ?? null
}

function save() {
    vscode.setState(state)
}

/** The mip's pixels as the chosen channels show them; a pathing map's as
 * its picture, or one flag (`state.flag`): white where it's set. */
function pixels(/** @type {Mip} */ mip) {
    const src = mip.rgba
    if (isPathing() && state.flag) {
        const cells = /** @type {Texture} */ (texture).cells
        const out = new Uint8ClampedArray(src.length)
        for (let i = 0; i < cells.length; i++) {
            const on = cells[i] & state.flag ? 255 : 0
            out[i * 4] = out[i * 4 + 1] = out[i * 4 + 2] = on
            out[i * 4 + 3] = 255
        }
        return new ImageData(out, mip.width, mip.height)
    }
    if (state.channels === 'rgba') return new ImageData(new Uint8ClampedArray(src.buffer, src.byteOffset, src.byteLength), mip.width, mip.height)
    const out = new Uint8ClampedArray(src.length)
    for (let i = 0; i < src.length; i += 4) {
        if (state.channels === 'rgb') {
            out[i] = src[i]
            out[i + 1] = src[i + 1]
            out[i + 2] = src[i + 2]
        } else {
            out[i] = out[i + 1] = out[i + 2] = src[i + 3]
        }
        out[i + 3] = 255
    }
    return new ImageData(out, mip.width, mip.height)
}

function draw() {
    const mip = currentMip()
    const usable = mip && mip.rgba.length > 0
    frame.hidden = !usable
    $('missing').hidden = !!usable
    if (!mip) return
    if (!usable) {
        $('missing-text').textContent = `Mip ${state.mip} (${mip.width}×${mip.height}): ${mip.error}`
        return
    }
    canvas.width = mip.width
    canvas.height = mip.height
    ctx.putImageData(pixels(mip), 0, 0)
    layout()
}

/** Sizes the canvas for the zoom; the image stays as drawn. */
function layout() {
    const mip = currentMip()
    if (!mip) return
    const s = scale()
    canvas.style.width = `${mip.width * s}px`
    canvas.style.height = `${mip.height * s}px`
    // Shrunk images look better smoothed; grown ones show their texels.
    stage.classList.toggle('smooth', s < 1)
    $('zoom-value').textContent = `${Math.round(s * 100)}%`
    $('zoom-fit').setAttribute('aria-pressed', String(state.zoom === 'fit'))
    if (pick) showPick()
    if (state.view === 'grid' && gridAt) showGrid()
    $('zoom-1').setAttribute('aria-pressed', String(state.zoom === 1))
}

/** @param {number} zoom  pixels per texel, or `fit` */
function setZoom(zoom, anchor = null) {
    const before = scale()
    const next = typeof zoom === 'number' ? Math.min(ZOOM_MAX, Math.max(ZOOM_MIN, zoom)) : zoom
    // Keep the point under the cursor where it is.
    const rect = canvas.getBoundingClientRect()
    const ax = anchor ? (anchor.x - rect.left) / before : 0
    const ay = anchor ? (anchor.y - rect.top) / before : 0
    state.zoom = next
    // Fit or 1:1 chosen: remembered for the pictures opened next.
    if (next === 'fit' || next === 1) vscode.postMessage({type: 'zoomMode', zoom: next})
    layout()
    if (anchor) {
        const after = scale()
        const moved = canvas.getBoundingClientRect()
        stage.scrollLeft += moved.left + ax * after - anchor.x
        stage.scrollTop += moved.top + ay * after - anchor.y
    }
    save()
}

function zoomBy(/** @type {number} */ factor, anchor = null) {
    setZoom(scale() * factor, anchor)
}

/** Builds a group of toggle buttons; `pick` runs on a click. */
function toggles(/** @type {HTMLElement} */ group, /** @type {[string, string, string?][]} */ items, /** @type {string} */ current, /** @type {(v: string) => void} */ pick) {
    group.querySelectorAll('button').forEach(b => b.remove())
    for (const [value, text, title] of items) {
        const b = document.createElement('button')
        b.textContent = text
        if (title) b.title = title
        b.setAttribute('aria-pressed', String(value === current))
        b.onclick = () => {
            group.querySelectorAll('button').forEach(o => o.setAttribute('aria-pressed', String(o === b)))
            pick(value)
        }
        group.append(b)
    }
}

function bytes(/** @type {number} */ n) {
    if (n < 1024) return `${n} B`
    if (n < 1048576) return `${(n / 1024).toFixed(1)} KB`
    return `${(n / 1048576).toFixed(1)} MB`
}

function show(/** @type {Texture} */ t, /** @type {number} */ size) {
    texture = t
    $('loading').hidden = true
    $('error').hidden = true
    $('viewer').hidden = false
    if (state.mip >= t.mips.length) state.mip = 0

    // A texture without alpha has nothing for the A view to show.
    if (t.alphaBits === 0 && state.channels !== 'rgba') state.channels = 'rgba'
    $('channels').hidden = t.alphaBits === 0 && !isPathing()
    // A pathing or shadow map isn't an icon's picture.
    $('as-icon').hidden = isPathing() || t.version === 'Shadows'
    $('remove-background').hidden = $('as-icon').hidden
    $('edit').hidden = $('as-icon').hidden
    if ($('as-icon').hidden) state.view = 'picture'

    const kind = !isPathing()
        ? (t.alphaBits ? `alpha ${t.alphaBits} bit` : 'no alpha')
        : t.encoding === 'Shadows' ? 'dark: shadow' : 'red no walking, green no flying, blue no building'
    $('info').textContent = [t.version, t.encoding, `${t.width}×${t.height}`, kind, bytes(size)].join(' · ')
    $('info').title = `${t.mips.length} mip${t.mips.length === 1 ? '' : 's'}`

    const mips = $('mips')
    mips.querySelectorAll('button').forEach(b => b.remove())
    t.mips.forEach((m, i) => {
        const b = document.createElement('button')
        b.textContent = `${m.width}×${m.height}`
        b.title = m.error ? `Mip ${i}: ${m.error}` : `Mip ${i}`
        if (m.error) b.classList.add('missing')
        b.setAttribute('aria-pressed', String(i === state.mip))
        b.onclick = () => selectMip(i)
        mips.append(b)
    })
    mips.hidden = t.mips.length < 2

    if (isPathing()) {
        // The picture, or one flag at a time.
        $('channels-label').textContent = 'Show'
        if (!t.flags.some(f => f.bit === state.flag)) state.flag = 0
        const items = /** @type {[string, string, string?][]} */ ([['0', t.encoding, t.encoding === 'Shadows' ? 'Dark: shadow' : 'Red: no walking, green: no flying, blue: no building']])
        for (const f of t.flags) items.push([String(f.bit), `0x${f.bit.toString(16).padStart(2, '0')}`, f.name])
        toggles($('channels'), items, String(state.flag), v => {
            state.flag = Number(v)
            save()
            draw()
        })
    } else {
        $('channels-label').textContent = 'Channels'
        toggles($('channels'), [['rgba', 'RGBA'], ['rgb', 'RGB', 'Ignore alpha'], ['a', 'A', 'Alpha as grayscale']], state.channels, v => {
            state.channels = v
            save()
            draw()
        })
    }
    toggles($('background'), [['checker', '▦', 'Checkerboard'], ['black', '■', 'Black'], ['white', '□', 'White']], state.background, v => {
        state.background = v
        frame.className = `frame ${v}`
        save()
    })
    frame.className = `frame ${state.background}`
    draw()
}

function selectMip(/** @type {number} */ i) {
    if (!texture || i < 0 || i >= texture.mips.length) return
    state.mip = i
    $('mips').querySelectorAll('button').forEach((b, j) => b.setAttribute('aria-pressed', String(j === i)))
    save()
    draw()
}

function fail(/** @type {string} */ message) {
    texture = null
    $('loading').hidden = true
    $('viewer').hidden = true
    $('error').hidden = false
    $('error-text').textContent = message
}

// The pixel under the cursor.
canvas.addEventListener('mousemove', e => {
    const mip = currentMip()
    if (!mip || !mip.rgba.length) return
    const s = scale()
    const rect = canvas.getBoundingClientRect()
    const x = Math.min(mip.width - 1, Math.max(0, Math.floor((e.clientX - rect.left) / s)))
    const y = Math.min(mip.height - 1, Math.max(0, Math.floor((e.clientY - rect.top) / s)))
    const i = (y * mip.width + x) * 4
    const [r, g, b, a] = mip.rgba.subarray(i, i + 4)
    const hex = [r, g, b, a].map(v => v.toString(16).padStart(2, '0')).join('').toUpperCase()
    if (isPathing()) {
        // The cell, counted from the bottom left as the file does, and its
        // flags by name.
        const t = /** @type {Texture} */ (texture)
        const cell = t.cells[y * mip.width + x]
        const names = t.flags.filter(f => cell & f.bit).map(f => f.name)
        $('pos').textContent = `${x}, ${mip.height - 1 - y}`
        $('rgba').textContent = names.length ? names.join(', ') : 'no flags'
        $('hex').textContent = `0x${cell.toString(16).padStart(2, '0').toUpperCase()}`
    } else {
        $('pos').textContent = `${x}, ${y}`
        $('rgba').textContent = `R ${r}  G ${g}  B ${b}  A ${a}`
        $('hex').textContent = `#${hex}`
    }
    $('swatch').style.background = `rgba(${r}, ${g}, ${b}, ${a / 255})`
    $('pixel').hidden = false
})
canvas.addEventListener('mouseleave', () => {
    $('pixel').hidden = true
})

// Ctrl/Cmd + wheel (and a trackpad pinch) zooms around the cursor.
stage.addEventListener('wheel', e => {
    if (!e.ctrlKey && !e.metaKey) return
    e.preventDefault()
    zoomBy(Math.exp(-e.deltaY * 0.01), {x: e.clientX, y: e.clientY})
}, {passive: false})

$('zoom-in').onclick = () => zoomBy(ZOOM_STEP)
$('zoom-out').onclick = () => zoomBy(1 / ZOOM_STEP)
$('zoom-fit').onclick = () => setZoom('fit')
$('zoom-1').onclick = () => setZoom(1)

$('convert').onclick = () => vscode.postMessage({type: 'convert'})
$('remove-background').onclick = () => setView(state.view === 'cutout' ? 'picture' : 'cutout')

/** The picture or its icons (`state.view`), the bar's picture tools with the picture. */
function setView(/** @type {string} */ view) {
    const was = state.view
    state.view = view
    save()
    const icon = view === 'icon'
    const cutout = view === 'cutout'
    const editing = view === 'edit'
    $('icons').hidden = !icon
    $('cutout').hidden = !cutout
    $('edit-bar').hidden = !editing
    $('edit').setAttribute('aria-pressed', String(editing))
    if (editing && was !== 'edit') startEdit()
    if (!editing && was === 'edit') stopEdit()
    const gridding = view === 'grid'
    $('grid-bar').hidden = !gridding
    $('cells').hidden = !gridding
    $('splitter').hidden = !gridding
    if (state.cellsWidth) $('cells').style.width = `${state.cellsWidth}px`
    $('grid').toggleAttribute('hidden', !gridding)
    $('grid-cut').setAttribute('aria-pressed', String(gridding))
    if (gridding && was !== 'grid') startGrid()
    if (!gridding) $('grid-handles').replaceChildren()
    frame.classList.toggle('gridding', gridding)
    $('main').hidden = icon
    for (const id of ['mips', 'channels', 'background']) $(id).classList.toggle('off', icon)
    document.querySelectorAll('.zoom').forEach(e => e.classList.toggle('off', icon))
    $('as-icon').setAttribute('aria-pressed', String(icon))
    $('remove-background').setAttribute('aria-pressed', String(cutout))
    if (icon) vscode.postMessage({type: 'icons'})
    if (cutout && was !== 'cutout') {
        if (texture && !original) original = {texture, size: shownSize}
        vscode.postMessage({type: 'cutoutSetup'})
    }
    if (!cutout && was === 'cutout') {
        vscode.postMessage({type: 'cutoutLeave'})
        if (original) show(original.texture, original.size)
        original = null
    }
}

$('edit').onclick = () => setView(state.view === 'edit' ? 'picture' : 'edit')
$('grid-cut').onclick = () => setView(state.view === 'grid' ? 'picture' : 'grid')

// Grid Cut: on each side an offset and a cell's size (no network finds a
// grid, so it's set by hand, guessed first from what's alike between
// the cells); the grid drawn over the picture, its cells beside it, the
// empty ones (clear, or the corner's colour) left out when asked.

/** The picture cut: the file's, its first mip that decodes. */
function gridPicture() {
    return (original?.texture ?? texture)?.mips.find(m => m.rgba.length) ?? null
}

// @ts-ignore: webview/grid.js
const Grid = window.Grid

/** The grid's settings (`state.grid`) for the picture shown. */
let gridAt = /** @type {any} */ (null)

function startGrid() {
    const p = gridPicture()
    if (!p) return
    if (texture && !original) original = {texture, size: shownSize}
    const keep = state.grid && state.grid.w === p.width && state.grid.h === p.height ? state.grid : null
    gridAt = keep ?? {...Grid.guess(p), square: false, skip: true, format: 'png', w: p.width, h: p.height}
    clampGrid(gridAt, p)
    state.grid = gridAt
    save()
    buildGridBar()
    showGrid()
}

/** The cells: each one's row, column and place; the empty ones said. */
function gridCells() {
    const p = gridPicture()
    return p && gridAt ? Grid.cells(p, gridAt) : []
}

/**
 * The grid over the picture, the cells beside it. Each line of the grid
 * has a triangle (the columns' on the top edge, the rows' on the left) to
 * drag: the first one is the offset, any other the cell's size (its
 * distance from the first over how many cells it's past it).
 */
function showGrid() {
    const p = gridPicture()
    const g = gridAt
    if (!p || !g) return
    const cells = gridCells()
    const cols = Math.max(1, Math.floor((p.width - g.ox) / g.cw))
    const rows = Math.max(1, Math.floor((p.height - g.oy) / g.ch))
    const svg = $('grid')
    svg.setAttribute('viewBox', `0 0 ${p.width} ${p.height}`)
    svg.setAttribute('preserveAspectRatio', 'none')
    const lines = []
    for (let k = 0; k <= cols; k++) lines.push(`<line class="${k < 2 ? 'key' : ''}" x1="${g.ox + k * g.cw}" y1="0" x2="${g.ox + k * g.cw}" y2="${p.height}"/>`)
    for (let k = 0; k <= rows; k++) lines.push(`<line class="${k < 2 ? 'key' : ''}" x1="0" y1="${g.oy + k * g.ch}" x2="${p.width}" y2="${g.oy + k * g.ch}"/>`)
    svg.innerHTML = cells.filter(c => c.empty).map(c => `<rect class="empty" x="${c.x}" y="${c.y}" width="${g.cw}" height="${g.ch}"/>`).join('') + lines.join('')
    placeHandles(cols, rows)
    const kept = cells.filter(c => !(g.skip && c.empty))
    const all = cells.length ? `${cells[cells.length - 1].col + 1}×${cells[cells.length - 1].row + 1}` : '0'
    $('grid-count').textContent = `${all} cells of ${g.cw}×${g.ch}${g.skip ? `, ${kept.length} not empty` : ''}`
    for (const k of ['ox', 'cw', 'oy', 'ch']) {
        const input = /** @type {HTMLInputElement | null} */ (document.getElementById(`grid-${k}`))
        if (input && document.activeElement !== input) input.value = String(g[k])
    }
    const box = $('cells')
    box.replaceChildren(el('p', {className: 'note', textContent: `${kept.length} cells of ${g.cw}×${g.ch}`}))
    for (const c of kept.slice(0, 400)) {
        const cv = /** @type {HTMLCanvasElement} */ (el('canvas', {width: g.cw, height: g.ch, title: `Row ${c.row + 1}, column ${c.col + 1}\nAt ${c.x}, ${c.y}`}))
        ;/** @type {CanvasRenderingContext2D} */ (cv.getContext('2d')).putImageData(new ImageData(new Uint8ClampedArray(Grid.pixels(p, c.x, c.y, g.cw, g.ch)), g.cw, g.ch), 0, 0)
        box.append(el('div', {className: 'cell'}, cv, `${c.row + 1}·${c.col + 1}`))
    }
}

/** The lines' triangles, where the zoom puts the lines. */
function placeHandles(/** @type {number} */ cols, /** @type {number} */ rows) {
    const g = gridAt
    const box = $('grid-handles')
    if (!g || state.view !== 'grid') {
        box.replaceChildren()
        return
    }
    const s = scale()
    const make = (/** @type {'x' | 'y'} */ axis, /** @type {number} */ k) => {
        const at = axis === 'x' ? g.ox + k * g.cw : g.oy + k * g.ch
        const h = el('div', {className: `handle handle-${axis}${k === 0 ? ' first' : ''}`, title: k === 0 ? (axis === 'x' ? 'X offset\nDrag: where the first column starts' : 'Y offset\nDrag: where the first row starts') : (axis === 'x' ? `Column line ${k}\nDrag: the cell\'s width (its distance from the first line over ${k})` : `Row line ${k}\nDrag: the cell\'s height (its distance from the first line over ${k})`)})
        if (axis === 'x') h.style.left = `${at * s}px`
        else h.style.top = `${at * s}px`
        h.addEventListener('mousedown', e => {
            e.preventDefault()
            e.stopPropagation()
            dragLine = {axis, k}
        })
        return h
    }
    const handles = []
    for (let k = 0; k <= cols; k++) handles.push(make('x', k))
    for (let k = 0; k <= rows; k++) handles.push(make('y', k))
    box.replaceChildren(...handles)
}

/**
 * The grid kept on the picture: the offsets inside it, a cell no bigger
 * than what's past its offset (so the first cell's far line stays on the
 * picture: moving the offset right narrows the cell).
 */
function clampGrid(/** @type {any} */ g, /** @type {{width: number, height: number}} */ p) {
    g.ox = Math.max(0, Math.min(p.width - 1, g.ox))
    g.oy = Math.max(0, Math.min(p.height - 1, g.oy))
    g.cw = Math.max(1, Math.min(p.width - g.ox, g.cw))
    g.ch = Math.max(1, Math.min(p.height - g.oy, g.ch))
}

/** The line dragged: its axis and which (0: the offset). */
let dragLine = /** @type {{axis: 'x' | 'y', k: number} | null} */ (null)
window.addEventListener('mousemove', e => {
    if (!dragLine || !gridAt) return
    const p = gridPicture()
    if (!p) return
    const r = canvas.getBoundingClientRect()
    const s = scale()
    const g = gridAt
    const {axis, k} = dragLine
    const at = Math.round(axis === 'x' ? (e.clientX - r.left) / s : (e.clientY - r.top) / s)
    const size = axis === 'x' ? p.width : p.height
    const [o, c] = axis === 'x' ? ['ox', 'cw'] : ['oy', 'ch']
    if (k === 0) g[o] = Math.max(0, Math.min(size - 1, at))
    else g[c] = Math.max(1, Math.round((Math.min(size, at) - g[o]) / k))
    if (g.square) g[axis === 'x' ? 'ch' : 'cw'] = g[c]
    clampGrid(g, p)
    if (g.square) g.cw = g.ch = Math.min(g.cw, g.ch)
    save()
    showGrid()
})
window.addEventListener('mouseup', () => (dragLine = null))

// The cells' width: the splitter dragged (kept with the page's state).
let splitFrom = /** @type {{x: number, width: number} | null} */ (null)
$('splitter').addEventListener('mousedown', e => {
    e.preventDefault()
    splitFrom = {x: e.clientX, width: $('cells').getBoundingClientRect().width}
    $('splitter').classList.add('dragging')
})
window.addEventListener('mousemove', e => {
    if (!splitFrom) return
    const width = Math.max(120, Math.min(window.innerWidth - 200, splitFrom.width + splitFrom.x - e.clientX))
    $('cells').style.width = `${width}px`
    state.cellsWidth = width
    if (state.zoom === 'fit') layout()
})
window.addEventListener('mouseup', () => {
    if (!splitFrom) return
    splitFrom = null
    $('splitter').classList.remove('dragging')
    save()
})

function buildGridBar() {
    const p = gridPicture()
    const g = gridAt
    if (!p || !g) return
    const bar = $('grid-bar')
    bar.replaceChildren()
    /** A number of `k` in min..max (the lines over the picture set them too). */
    const field = (/** @type {string} */ k, /** @type {string} */ name, /** @type {number} */ min, /** @type {number} */ max, /** @type {string} */ title) => {
        const num = /** @type {HTMLInputElement} */ (el('input', {id: `grid-${k}`, type: 'number', min, max, value: g[k]}))
        num.onchange = () => {
            g[k] = Math.max(min, Math.min(max, Math.round(+num.value) || min))
            if (g.square && (k === 'cw' || k === 'ch')) g[k === 'cw' ? 'ch' : 'cw'] = g[k]
            clampGrid(g, p)
            if (g.square) g.cw = g.ch = Math.min(g.cw, g.ch)
            save()
            showGrid()
        }
        return el('label', {title}, name, num)
    }
    const check = (/** @type {string} */ k, /** @type {string} */ name, /** @type {string} */ title) => el('label', {title}, el('input', {type: 'checkbox', checked: g[k], onchange: (/** @type {Event} */ e) => {
        g[k] = /** @type {HTMLInputElement} */ (e.target).checked
        if (k === 'square' && g.square) {
            g.ch = Math.min(g.cw, p.height)
            buildGridBar()
        }
        save()
        showGrid()
    }}), name)
    const format = el('select', {title: 'The cells\' format', onchange: (/** @type {Event} */ e) => {
        g.format = /** @type {HTMLSelectElement} */ (e.target).value
        save()
    }}, ...['png', 'blp', 'tga'].map(f => el('option', {value: f, selected: f === g.format, textContent: f.toUpperCase()})))
    bar.append(
        el('span', {className: 'info', textContent: 'Drag the lines\' triangles over the picture:'}),
        field('ox', 'X', 0, p.width - 1, 'X offset\nWhere the first column starts (the first vertical line)'),
        field('cw', 'W', 1, p.width, 'Cell width\nThe distance between two vertical lines'),
        el('span', {className: 'sep'}),
        field('oy', 'Y', 0, p.height - 1, 'Y offset\nWhere the first row starts (the first horizontal line)'),
        field('ch', 'H', 1, p.height, 'Cell height\nThe distance between two horizontal lines'),
        el('span', {className: 'sep'}),
        check('square', 'Square', 'The cells square: the height the width'),
        check('skip', 'Skip empty', 'Cells all clear, or all the corner\'s colour, left out'),
        hotkey(el('button', {className: 'icon', title: 'Guess\nThe grid guessed again from what\'s alike between the cells', onclick: () => {
            Object.assign(g, Grid.guess(p))
            buildGridBar()
            showGrid()
        }}, el('i', {className: 'fa-solid fa-wand-magic-sparkles'})), 'Shift+G'),
        el('span', {className: 'spacer'}),
        el('span', {id: 'grid-count', className: 'info'}),
        format,
        hotkey(el('button', {className: 'icon primary', title: 'Save\nThe cells into a folder beside the picture (<name>_cells), each <name>_<row>_<column>', onclick: saveGrid}, el('i', {className: 'fa-solid fa-floppy-disk'})), 'Ctrl+S'),
    )
}

function saveGrid() {
    const p = gridPicture()
    const g = gridAt
    if (!p || !g) return
    const cells = gridCells().filter(c => !(g.skip && c.empty)).map(c => ({row: c.row, col: c.col, width: g.cw, height: g.ch, rgba: Grid.pixels(p, c.x, c.y, g.cw, g.ch)}))
    vscode.postMessage({type: 'gridSave', format: g.format, cells, grid: {ox: g.ox, cw: g.cw, oy: g.oy, ch: g.ch, skip: g.skip, format: g.format}})
}

// Edit: the picture changed as asked, each change undone and done again,
// saved into the file (in its format) or as another.

/** @typedef {{width: number, height: number, rgba: Uint8Array}} Pixels */
/** What it was before each change, and after for redo. */
let undo = /** @type {Pixels[]} */ ([])
let redo = /** @type {Pixels[]} */ ([])
/** The picture as edited. */
let work = /** @type {Pixels | null} */ (null)
/** The part picked to crop to, in texels. */
let pick = /** @type {{x: number, y: number, w: number, h: number} | null} */ (null)

function startEdit() {
    const base = (original?.texture ?? texture)?.mips.find(m => m.rgba.length)
    if (!base) return
    if (!original && texture) original = {texture, size: shownSize}
    work = {width: base.width, height: base.height, rgba: new Uint8Array(base.rgba)}
    undo = []
    redo = []
    pick = null
    buildEditBar()
    showWork()
}

function stopEdit() {
    work = null
    pick = null
    $('selection').hidden = true
    $('edit-status').textContent = ''
    if (original) show(original.texture, original.size)
    original = null
}

/** The picture as edited, shown. */
function showWork() {
    if (!work) return
    const t = {error: '', version: 'Edited', encoding: `${work.width}×${work.height}`, alphaBits: 8, width: work.width, height: work.height, mips: [{width: work.width, height: work.height, error: '', rgba: work.rgba}], cells: new Uint8Array(), flags: []}
    show(/** @type {Texture} */ (t), work.rgba.length)
    $('edit-w').value = String(work.width)
    $('edit-h').value = String(work.height)
    $('edit-undo').disabled = !undo.length
    $('edit-redo').disabled = !redo.length
    showPick()
}

/** A change: `f` makes the new pixels of the old. */
function change(/** @type {(p: Pixels) => Pixels | null} */ f) {
    if (!work) return
    const next = f(work)
    if (!next || next.width < 1 || next.height < 1) return
    undo.push(work)
    redo = []
    work = next
    pick = null
    showWork()
}

/** Pixels from a canvas's. */
function fromCanvas(/** @type {HTMLCanvasElement} */ c) {
    const d = /** @type {CanvasRenderingContext2D} */ (c.getContext('2d')).getImageData(0, 0, c.width, c.height)
    return {width: c.width, height: c.height, rgba: new Uint8Array(d.data.buffer)}
}

/** A canvas of `p`. */
function toCanvas(/** @type {Pixels} */ p) {
    const c = document.createElement('canvas')
    c.width = p.width
    c.height = p.height
    ;/** @type {CanvasRenderingContext2D} */ (c.getContext('2d')).putImageData(new ImageData(new Uint8ClampedArray(p.rgba), p.width, p.height), 0, 0)
    return c
}

/** `p`'s part at x, y of w×h (what's past it clear). */
function crop(/** @type {Pixels} */ p, /** @type {number} */ x, /** @type {number} */ y, /** @type {number} */ w, /** @type {number} */ h) {
    const out = new Uint8Array(w * h * 4)
    for (let row = 0; row < h; row++) {
        const sy = y + row
        if (sy < 0 || sy >= p.height) continue
        for (let col = 0; col < w; col++) {
            const sx = x + col
            if (sx < 0 || sx >= p.width) continue
            out.set(p.rgba.subarray((sy * p.width + sx) * 4, (sy * p.width + sx) * 4 + 4), (row * w + col) * 4)
        }
    }
    return {width: w, height: h, rgba: out}
}

/** What's around the picture that's all alike: clear, else the corner's colour. */
function trimBox(/** @type {Pixels} */ p) {
    const at = (/** @type {number} */ x, /** @type {number} */ y) => (y * p.width + x) * 4
    const corner = p.rgba.subarray(0, 4)
    const clear = corner[3] === 0
    const same = (/** @type {number} */ i) => clear ? p.rgba[i + 3] === 0 : Math.abs(p.rgba[i] - corner[0]) + Math.abs(p.rgba[i + 1] - corner[1]) + Math.abs(p.rgba[i + 2] - corner[2]) + Math.abs(p.rgba[i + 3] - corner[3]) <= 12
    let [x0, y0, x1, y1] = [p.width, p.height, -1, -1]
    for (let y = 0; y < p.height; y++) for (let x = 0; x < p.width; x++) {
        if (same(at(x, y))) continue
        x0 = Math.min(x0, x)
        y0 = Math.min(y0, y)
        x1 = Math.max(x1, x)
        y1 = Math.max(y1, y)
    }
    return x1 < 0 ? null : {x: x0, y: y0, w: x1 - x0 + 1, h: y1 - y0 + 1}
}

function rotate(/** @type {Pixels} */ p, /** @type {boolean} */ clockwise) {
    const out = new Uint8Array(p.rgba.length)
    for (let y = 0; y < p.height; y++) for (let x = 0; x < p.width; x++) {
        const [nx, ny] = clockwise ? [p.height - 1 - y, x] : [y, p.width - 1 - x]
        out.set(p.rgba.subarray((y * p.width + x) * 4, (y * p.width + x) * 4 + 4), (ny * p.height + nx) * 4)
    }
    return {width: p.height, height: p.width, rgba: out}
}

function flip(/** @type {Pixels} */ p, /** @type {boolean} */ across) {
    const out = new Uint8Array(p.rgba.length)
    for (let y = 0; y < p.height; y++) for (let x = 0; x < p.width; x++) {
        const [nx, ny] = across ? [p.width - 1 - x, y] : [x, p.height - 1 - y]
        out.set(p.rgba.subarray((y * p.width + x) * 4, (y * p.width + x) * 4 + 4), (ny * p.width + nx) * 4)
    }
    return {width: p.width, height: p.height, rgba: out}
}

/** `p` scaled to w×h, smoothly (step by halves when shrinking a lot). */
function resize(/** @type {Pixels} */ p, /** @type {number} */ w, /** @type {number} */ h) {
    let c = toCanvas(p)
    while (c.width / 2 >= w && c.height / 2 >= h) {
        const half = document.createElement('canvas')
        half.width = Math.max(w, Math.round(c.width / 2))
        half.height = Math.max(h, Math.round(c.height / 2))
        const hc = /** @type {CanvasRenderingContext2D} */ (half.getContext('2d'))
        hc.imageSmoothingQuality = 'high'
        hc.drawImage(c, 0, 0, half.width, half.height)
        c = half
    }
    const out = document.createElement('canvas')
    out.width = w
    out.height = h
    const oc = /** @type {CanvasRenderingContext2D} */ (out.getContext('2d'))
    oc.imageSmoothingQuality = 'high'
    oc.drawImage(c, 0, 0, w, h)
    return fromCanvas(out)
}

const pow2 = (/** @type {number} */ n) => 2 ** Math.round(Math.log2(Math.max(1, n)))

/** The edit tools (see `setView`). */
function buildEditBar() {
    const bar = $('edit-bar')
    bar.replaceChildren()
    /** A tool: its name and what it does (`title`'s first line, then the rest), its key. */
    const tool = (/** @type {string} */ id, /** @type {string} */ fa, /** @type {string} */ title, /** @type {() => void} */ run, primary = false, /** @type {string} */ hotkey = '') => {
        const b = el('button', {id, className: primary ? 'icon primary' : 'icon', title, onclick: run}, el('i', {className: `fa-solid fa-${fa}`}))
        if (hotkey) b.dataset.hotkey = hotkey
        return b
    }
    const sep = () => el('span', {className: 'sep'})
    const lock = el('input', {type: 'checkbox', checked: true, title: 'Keep its shape'})
    const w = el('input', {id: 'edit-w', type: 'number', min: 1, max: 8192, title: 'Width', oninput: () => {
        if (work && lock.checked) h.value = String(Math.max(1, Math.round(+w.value * work.height / work.width)))
    }})
    const h = el('input', {id: 'edit-h', type: 'number', min: 1, max: 8192, title: 'Height', oninput: () => {
        if (work && lock.checked) w.value = String(Math.max(1, Math.round(+h.value * work.width / work.height)))
    }})
    const sized = (/** @type {number} */ nw, /** @type {number} */ nh) => change(p => nw === p.width && nh === p.height ? null : resize(p, nw, nh))
    bar.append(
        tool('edit-crop', 'crop-simple', 'Crop\nTo the part picked: drag over the picture', () => change(p => pick ? crop(p, pick.x, pick.y, pick.w, pick.h) : null), false, 'Enter'),
        tool('edit-trim', 'border-none', 'Trim\nThe edges that are clear (or of the corner\'s colour) cut off', () => change(p => {
            const b = trimBox(p)
            return b && (b.w !== p.width || b.h !== p.height) ? crop(p, b.x, b.y, b.w, b.h) : null
        }), false, 'T'),
        tool('edit-square', 'square', 'Square\nMade square, clear around it', () => change(p => {
            const n = Math.max(p.width, p.height)
            return n === p.width && n === p.height ? null : crop(p, -Math.floor((n - p.width) / 2), -Math.floor((n - p.height) / 2), n, n)
        }), false, 'Q'),
        sep(),
        tool('edit-left', 'rotate-left', 'Rotate left', () => change(p => rotate(p, false)), false, 'Shift+R'),
        tool('edit-right', 'rotate-right', 'Rotate right', () => change(p => rotate(p, true)), false, 'R'),
        tool('edit-flip-x', 'arrows-left-right', 'Flip left to right', () => change(p => flip(p, true)), false, 'H'),
        tool('edit-flip-y', 'arrows-up-down', 'Flip upside down', () => change(p => flip(p, false)), false, 'V'),
        sep(),
        el('label', {title: 'Its size'}, w, '×', h, lock),
        tool('edit-resize', 'ruler-combined', 'Resize\nTo the size beside it', () => sized(Math.max(1, +w.value | 0), Math.max(1, +h.value | 0))),
        tool('edit-pow2', 'table-cells-large', 'Powers of two\nEach side the nearest power of two, as BLP keeps them', () => change(p => pow2(p.width) === p.width && pow2(p.height) === p.height ? null : resize(p, pow2(p.width), pow2(p.height))), false, 'P'),
        ...[64, 128, 256].map(n => el('button', {className: 'size', textContent: String(n), title: `${n}×${n}: an icon (64), Reforged's (256)`, onclick: () => sized(n, n)})),
        sep(),
        tool('edit-undo', 'arrow-rotate-left', 'Undo', editUndo, false, 'Ctrl+Z'),
        tool('edit-redo', 'arrow-rotate-right', 'Redo', editRedo, false, 'Ctrl+Shift+Z'),
        tool('edit-reset', 'rotate', 'Back to the file\nEvery change undone (Undo brings them back one by one)', () => {
            if (undo.length) change(() => undo[0])
        }),
        el('span', {className: 'spacer'}),
        tool('edit-save-as', 'file-export', 'Save as…\nAnother file or format: BLP, PNG, TGA, JPEG', () => saveWork(true), false, 'Ctrl+Shift+S'),
        tool('edit-save', 'floppy-disk', 'Save\nInto the file, in its format', () => saveWork(false), true, 'Ctrl+S'),
    )
}

function editUndo() {
    if (!work || !undo.length) return
    redo.push(work)
    work = /** @type {Pixels} */ (undo.pop())
    pick = null
    showWork()
}

function editRedo() {
    if (!work || !redo.length) return
    undo.push(work)
    work = /** @type {Pixels} */ (redo.pop())
    pick = null
    showWork()
}

function saveWork(/** @type {boolean} */ as) {
    if (!work) return
    vscode.postMessage({type: 'editSave', as, width: work.width, height: work.height, rgba: work.rgba})
}

/** The part picked, over the picture. */
function showPick() {
    const box = $('selection')
    if (!pick || !work) {
        box.hidden = true
        $('edit-status').textContent = work ? `${work.width}×${work.height}${undo.length ? `, ${undo.length} change${undo.length === 1 ? '' : 's'}` : ''}` : ''
        return
    }
    const s = scale()
    Object.assign(box.style, {left: `${pick.x * s}px`, top: `${pick.y * s}px`, width: `${pick.w * s}px`, height: `${pick.h * s}px`})
    box.hidden = false
    $('edit-status').textContent = `picked ${pick.w}×${pick.h} at ${pick.x}, ${pick.y}`
}

// Picking a part: dragging over the picture.
let dragFrom = /** @type {{x: number, y: number} | null} */ (null)
const texelAt = (/** @type {MouseEvent} */ e) => {
    const r = canvas.getBoundingClientRect()
    const s = scale()
    return {x: Math.max(0, Math.min(canvas.width, Math.round((e.clientX - r.left) / s))), y: Math.max(0, Math.min(canvas.height, Math.round((e.clientY - r.top) / s)))}
}
canvas.addEventListener('mousedown', e => {
    if (state.view !== 'edit' || e.button !== 0) return
    dragFrom = texelAt(e)
    pick = null
    showPick()
    e.preventDefault()
})
window.addEventListener('mousemove', e => {
    if (!dragFrom) return
    const at = texelAt(e)
    const x = Math.min(at.x, dragFrom.x)
    const y = Math.min(at.y, dragFrom.y)
    pick = {x, y, w: Math.abs(at.x - dragFrom.x), h: Math.abs(at.y - dragFrom.y)}
    if (!pick.w || !pick.h) pick = null
    showPick()
})
window.addEventListener('mouseup', () => dragFrom = null)

// Remove Background: the picture as cut, the settings to cut it with.

/** The picture as the file has it, while the cut one is shown. */
let original = /** @type {{texture: Texture, size: number} | null} */ (null)
/** The size of the file shown, for its info. */
let shownSize = 0
/** The settings (`rmbg.js`'s `cutSettings`). */
let cut = /** @type {any} */ (null)
let cutTimer = 0

function askCut() {
    clearTimeout(cutTimer)
    cutTimer = setTimeout(() => {
        $('cutout-status').textContent = 'Cutting…'
        vscode.postMessage({type: 'cutout', cut})
    }, 60)
}

/** The settings' controls, from the networks there are and the settings. */
function setupCutout(/** @type {any} */ msg) {
    cut = msg.settings
    const box = $('cutout')
    box.replaceChildren()
    const set = (/** @type {string} */ k, /** @type {any} */ v) => {
        cut[k] = v
        askCut()
    }
    const range = (/** @type {string} */ k, /** @type {string} */ name, /** @type {number} */ min, /** @type {number} */ max, /** @type {number} */ step, /** @type {string} */ title) => {
        const out = el('span', {className: 'value', textContent: String(cut[k])})
        return el('label', {title}, name, el('input', {type: 'range', min, max, step, value: cut[k], oninput: (/** @type {Event} */ e) => {
            const v = +(/** @type {HTMLInputElement} */ (e.target).value)
            out.textContent = String(v)
            set(k, v)
        }}), out)
    }
    const check = (/** @type {string} */ k, /** @type {string} */ name, /** @type {string} */ title, /** @type {() => void} */ after = () => {}) =>
        el('label', {title}, el('input', {type: 'checkbox', checked: cut[k], onchange: (/** @type {Event} */ e) => {
            set(k, /** @type {HTMLInputElement} */ (e.target).checked)
            after()
        }}), name)
    const networks = el('select', {title: 'The network that finds what is in front; one not downloaded is downloaded', onchange: (/** @type {Event} */ e) => set('model', /** @type {HTMLSelectElement} */ (e.target).value)},
        ...msg.models.map((/** @type {any} */ m) => el('option', {value: m.id, selected: m.id === cut.model, textContent: `${m.state === 'ready' ? '✓ ' : m.state === 'update' ? '↑ ' : ''}${m.title}${m.size ? ` (${Math.round(m.size / 1048576)} MB)` : ''}`, title: m.about})))
    if (!cut.model) cut.model = msg.models.find((/** @type {any} */ m) => m.state === 'ready')?.id ?? msg.models[0]?.id
    networks.value = cut.model
    const stickerControls = el('span', {className: 'group sticker'},
        range('stickerWidth', 'Width', 0, 40, 1, 'The outline, in pixels'),
        range('stickerFeather', 'Feather', 0, 10, 0.5, 'How far past it the outline fades'),
        el('label', {title: 'The outline\'s colour'}, 'Colour', el('input', {type: 'color', value: cut.stickerColor, oninput: (/** @type {Event} */ e) => set('stickerColor', /** @type {HTMLInputElement} */ (e.target).value)})),
        check('stickerPad', 'Grow', 'The picture made bigger by the outline, so none of it is cut off'))
    const showSticker = () => stickerControls.classList.toggle('off', !cut.sticker)
    const catalogButton = hotkey(el('button', {className: 'icon', title: 'Networks…\nThe catalog: download, update, delete, pick the one used', onclick: () => vscode.postMessage({type: 'cutoutNetworks', cut})}, el('i', {className: 'fa-solid fa-cloud-arrow-down'})), 'N')
    box.append(
        el('label', {}, 'Network', networks, catalogButton),
        range('threshold', 'Strictness', 0, 254, 1, 'Under it clear, the rest stretched to opaque; 0: the mask as the network gives it'),
        check('binary', 'Hard edge', 'Clear or opaque, nothing between'),
        check('sticker', 'Sticker', 'An outline around what is left', showSticker),
        stickerControls,
        el('span', {className: 'spacer'}),
        el('span', {id: 'cutout-status', className: 'info'}),
        hotkey(el('button', {className: 'icon primary', title: 'Save\nWrite it beside the picture as .nobg.png; these settings become Remove Background\'s (the Explorer\'s too)', onclick: () => vscode.postMessage({type: 'cutoutSave', cut})}, el('i', {className: 'fa-solid fa-floppy-disk'})), 'Ctrl+S'),
    )
    showSticker()
    askCut()
}

/** The picture as cut. */
function showCut(/** @type {any} */ msg) {
    if (state.view !== 'cutout') return
    if (msg.error) {
        $('cutout-status').textContent = msg.error
        $('cutout-status').classList.add('error')
        return
    }
    $('cutout-status').classList.remove('error')
    $('cutout-status').textContent = msg.ms ? `the network: ${msg.ms} ms` : ''
    const t = {error: '', version: 'Without background', encoding: msg.title, alphaBits: 8, width: msg.width, height: msg.height, mips: [{width: msg.width, height: msg.height, error: '', rgba: msg.rgba}], cells: new Uint8Array(), flags: []}
    show(/** @type {Texture} */ (t), msg.rgba.length)
}

$('as-icon').onclick = () => setView(state.view === 'icon' ? 'picture' : 'icon')

/** `e` with a key the kit binds to it (`data-hotkey`). */
const hotkey = (/** @type {HTMLElement} */ e, /** @type {string} */ key) => {
    e.dataset.hotkey = key
    return e
}

const el = (/** @type {string} */ tag, /** @type {Record<string, any>} */ props = {}, /** @type {(Node | string)[]} */ ...kids) => {
    const e = Object.assign(document.createElement(tag), props)
    e.append(...kids)
    return e
}

/** The icons of every set (see the header). */
function showIcons(/** @type {any} */ p) {
    const box = $('icons')
    box.replaceChildren()
    if (p.error) {
        box.append(el('p', {className: 'note warn', textContent: `Can't make icons of it: ${p.error}`}))
        return
    }
    box.append(el('p', {
        className: p.inSource ? 'note' : 'note warn',
        textContent: p.inSource
            ? `${p.name}: made with the set marked, as the maps of the project ask for them; its settings are in ${p.name}.bni beside it.`
            : `${p.name} isn't in the project's icons folder${p.source ? ` (${p.source})` : ''}: what it would be made as, but no map gets it.`,
    }))
    for (const set of p.sets) {
        const current = set.name === p.set
        const head = el('h3', {},
            el('input', {type: 'radio', name: 'set', checked: current, title: `Make ${p.name} with ${set.title}`, onchange: () => vscode.postMessage({type: 'iconSetting', key: 'set', value: set.name})}),
            el('span', {textContent: set.title}),
            el('span', {className: 'own', textContent: set.own ? `the project's (${set.name})` : `built in (${set.name})`}))
        const section = el('section', {className: current ? 'icon-set current' : 'icon-set'}, head)
        for (const issue of set.issues) section.append(el('p', {className: 'issue', textContent: issue}))
        if (set.params.length) {
            const params = el('div', {className: 'params'})
            for (const param of set.params) {
                const value = param.value || param.default
                const send = (/** @type {string} */ v) => vscode.postMessage({type: 'iconSetting', key: param.name, value: v === param.default ? '' : v})
                const input = param.values.length
                    ? el('select', {onchange: (/** @type {Event} */ e) => send(/** @type {HTMLSelectElement} */ (e.target).value)}, ...param.values.map((/** @type {string} */ v) => el('option', {value: v, textContent: v, selected: v === value})))
                    : el('input', {type: 'text', value, placeholder: param.default, onchange: (/** @type {Event} */ e) => send(/** @type {HTMLInputElement} */ (e.target).value)})
                params.append(el('label', {}, `${param.name}`, input))
            }
            section.append(params)
        }
        const variants = el('div', {className: 'variants'})
        for (const v of set.variants) {
            const figure = el('figure', {title: v.path})
            if (v.png) {
                // Shown no bigger than 128: Reforged's 256 at half.
                const shown = Math.min(128, v.width)
                figure.append(el('img', {src: v.png, width: shown, height: Math.round(v.height * shown / v.width), alt: v.name}))
            } else figure.append(el('span', {className: 'error', textContent: v.error}))
            figure.append(el('figcaption', {textContent: v.name}))
            variants.append(figure)
        }
        section.append(variants)
        box.append(section)
    }
}

$('save').onclick = () => {
    const mip = currentMip()
    if (!mip || !mip.rgba.length) return
    // The mip itself, whatever the view shows.
    const out = document.createElement('canvas')
    out.width = mip.width
    out.height = mip.height
    const c = /** @type {CanvasRenderingContext2D} */ (out.getContext('2d'))
    c.putImageData(new ImageData(new Uint8ClampedArray(mip.rgba), mip.width, mip.height), 0, 0)
    out.toBlob(async blob => {
        if (!blob) return
        vscode.postMessage({type: 'save', mip: state.mip, png: new Uint8Array(await blob.arrayBuffer())})
    }, 'image/png')
}

document.addEventListener('keydown', e => {
    if (e.target instanceof HTMLInputElement) return
    if (state.view === 'edit') {
        if (e.key === 'Escape' && pick) {
            pick = null
            showPick()
            return
        }
    }
    if (e.key === '+' || e.key === '=') zoomBy(ZOOM_STEP)
    else if (e.key === '-') zoomBy(1 / ZOOM_STEP)
    else if (e.key === '0') setZoom('fit')
    else if (e.key === '1') setZoom(1)
    else if (e.key === '[' || e.key === 'PageUp') selectMip(state.mip - 1)
    else if (e.key === ']' || e.key === 'PageDown') selectMip(state.mip + 1)
    else return
    e.preventDefault()
})

new ResizeObserver(() => state.zoom === 'fit' && layout()).observe(stage)

window.addEventListener('message', e => {
    const msg = e.data
    if (msg.type === 'texture') {
        if (msg.texture.error) fail(msg.texture.error)
        else if (state.view === 'edit' && work) {
            // Saved (or changed on disk): the file as it is now.
            original = {texture: msg.texture, size: msg.size}
            setView('picture')
        } else if (state.view === 'cutout' && original) {
            // The file changed: cut again.
            original = {texture: msg.texture, size: msg.size}
            askCut()
        } else {
            shownSize = msg.size
            show(msg.texture, msg.size)
        }
        if (state.view === 'icon') setView('icon')
        if ((state.view === 'cutout' && !cut) || (state.view === 'edit' && !work) || (state.view === 'grid' && !gridAt)) {
            // Opened in Remove Background or Edit (the page's state kept): into it.
            const v = state.view
            state.view = 'picture'
            setView(v)
        }
    } else if (msg.type === 'cutoutSetup') {
        setupCutout(msg)
    } else if (msg.type === 'cutout') {
        showCut(msg)
    } else if (msg.type === 'hover') {
        // The tests: the pointer over an element, its tooltip shown.
        document.getElementById(msg.id)?.dispatchEvent(new MouseEvent('mouseover', {bubbles: true}))
    } else if (msg.type === 'gridSet') {
        // The tests: the grid set as the sliders would.
        const p = gridPicture()
        if (gridAt && p) {
            Object.assign(gridAt, msg.grid)
            clampGrid(gridAt, p)
            buildGridBar()
            showGrid()
            saveGrid()
        }
    } else if (msg.type === 'view') {
        setView(msg.view)
    } else if (msg.type === 'icons') {
        if (state.view === 'icon') showIcons(msg.preview)
    } else if (msg.type === 'error') {
        fail(msg.message)
    }
})

vscode.postMessage({type: 'ready'})
