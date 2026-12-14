// @ts-check
'use strict'

// The Frames view's page: an FDF's frames drawn in the game's 0.8 by 0.6
// screen, as `editor/src/frames.rs` lays them out. One picked (here, in
// the tree, by the text's cursor) shows what it is and its place; dragged,
// or by its sides' and corners' handles, its place is changed in the text.
// The Console view's page too (`data.units`): the game's console as a unit
// of the map has it (`editor/src/console.rs`), its units picked in the bar,
// its menus opened by their buttons; where a function of the map's code
// (the bar's "Frames by") puts its frames or makes its own, one moved
// changes its calls; with the bar's "Play" the mouse is the player's: the
// triggers the function has for its frames run.

;(() => {
    // @ts-ignore
    const vscode = acquireVsCodeApi()
    const $ = (/** @type {string} */ id) => /** @type {any} */ (document.getElementById(id))
    const screen = /** @type {HTMLCanvasElement} */ ($('screen'))
    const g = /** @type {CanvasRenderingContext2D} */ (screen.getContext('2d'))
    /** The screen's size in the game's units. */
    const W = 0.8, H = 0.6
    /** A text's em for its height (`frames.rs`'s `EM`). */
    const EM = 0.965

    /** @type {{frames: any[], shown: string, nodes: any[], problems: any[], textures: string[], fonts: string[], units?: any, picked?: number, card?: string, moves?: any, viewer?: number, race?: string}} */
    let data = {frames: [], shown: '', nodes: [], problems: [], textures: [], fonts: []}
    /** @type {Map<string, ImageBitmap | null>} a texture asked: its picture once it's here */
    const textures = new Map()
    /** @type {Map<string, string | null>} a font's family, once it's here */
    const fonts = new Map()
    let picked = -1
    /** Pixels for a unit. */
    let scale = 1
    /** The models drawn in it (`console-models.js`). */
    // @ts-ignore
    const models = typeof ConsoleModels === 'undefined' ? null : new ConsoleModels(m => vscode.postMessage(m), rects => again(rects))
    /** @type {null | {from: number[], hold: number[], rect: number[], now: number[], moved: boolean}} */
    let drag = null

    const num = (/** @type {number} */ v) => String(Math.round(v * 100000) / 100000)
    const label = (/** @type {any} */ n) => n.name || n.about?.name || origin(n) || (n.part ? `${n.part}'s` : n.draw?.file?.split('\\').pop() || 'no name')
    /** `COMMAND_BUTTON 3`: what code asks the game for it by. */
    const origin = (/** @type {any} */ n) => /^BlzGetOriginFrame\(ORIGIN_FRAME_(\w+), (\d+)\)/.exec(n.code ?? '')?.slice(1).join(' ')

    function say(/** @type {string} */ text, error = false) {
        $('said').textContent = text
        $('said').className = error ? 'error' : ''
    }

    // ---- what's drawn

    const x = (/** @type {number} */ v) => v * scale
    const y = (/** @type {number} */ v) => (H - v) * scale

    const picture = (/** @type {string | null | undefined} */ file) => (file ? textures.get(file) ?? null : null)

    /** An image's part tiled over a rectangle (`size`: a tile's side). */
    function tiled(/** @type {ImageBitmap} */ img, /** @type {number[]} */ [l, t, w, h], /** @type {number} */ size) {
        g.save()
        g.beginPath()
        g.rect(l, t, w, h)
        g.clip()
        for (let py = t; py < t + h; py += size) for (let px = l; px < l + w; px += size) g.drawImage(img, px, py, size, size)
        g.restore()
    }

    function backdrop(/** @type {any} */ d, /** @type {number[]} */ [l, b, r, t]) {
        const bg = picture(d.background)
        if (bg) {
            const [a = 0, e = a, f = a, c = a] = d.insets
            const box = [x(l + a), y(t - e), x(r - l - a - c), x(t - b - e - f)]
            if (box[2] > 0 && box[3] > 0) {
                if (d.tile && d.size > 0) tiled(bg, box, x(d.size))
                else if (d.mirrored) {
                    g.save()
                    g.translate(box[0] + box[2], box[1])
                    g.scale(-1, 1)
                    g.drawImage(bg, 0, 0, box[2], box[3])
                    g.restore()
                } else g.drawImage(bg, box[0], box[1], box[2], box[3])
            }
        }
        const edge = picture(d.edge)
        const s = x(d.cornerSize ?? 0)
        if (!edge || s <= 0) return
        // Eight squares side by side: the left, right, top, bottom sides
        // (the last two turned), the corners UL, UR, BL, BR.
        const flags = new Set(d.corners.split('|'))
        const cell = edge.width / 8
        const [px, py, w, h] = [x(l), y(t), x(r - l), x(t - b)]
        const part = (/** @type {number} */ i, /** @type {number} */ dx, /** @type {number} */ dy, /** @type {number} */ dw, /** @type {number} */ dh) => g.drawImage(edge, i * cell, 0, cell, edge.height, dx, dy, dw, dh)
        /** A side: squares along it, the last cut. */
        const side = (/** @type {number} */ i, /** @type {number} */ dx, /** @type {number} */ dy, /** @type {number} */ long, /** @type {boolean} */ across) => {
            if (long <= 0) return
            g.save()
            g.beginPath()
            if (across) g.rect(dx, dy, long, s)
            else g.rect(dx, dy, s, long)
            g.clip()
            if (across) {
                // A quarter turn clockwise: the square's left is the top.
                g.translate(dx, dy)
                g.rotate(Math.PI / 2)
                for (let at = 0; at < long; at += s) part(i, 0, -at - s, s, s)
            } else for (let at = 0; at < long; at += s) part(i, dx, dy + at, s, s)
            g.restore()
        }
        if (flags.has('L')) side(0, px, py + s, h - 2 * s, false)
        if (flags.has('R')) side(1, px + w - s, py + s, h - 2 * s, false)
        if (flags.has('T')) side(2, px + s, py, w - 2 * s, true)
        if (flags.has('B')) side(3, px + s, py + h - s, w - 2 * s, true)
        if (flags.has('UL')) part(4, px, py, s, s)
        if (flags.has('UR')) part(5, px + w - s, py, s, s)
        if (flags.has('BL')) part(6, px, py + h - s, s, s)
        if (flags.has('BR')) part(7, px + w - s, py + h - s, s, s)
    }

    const css = (/** @type {number[]} */ c) => `rgba(${c.slice(0, 3).map(v => Math.round(v * 255)).join(',')},${c[3] ?? 1})`

    /** A text's lines of coloured pieces, broken at `width`. */
    function pieces(/** @type {string} */ text, /** @type {string} */ color, /** @type {number} */ width) {
        /** @type {{text: string, color: string}[][]} */
        const lines = [[]]
        let now = color
        for (const part of text.split(/(\|[cC][0-9a-fA-F]{8}|\|[rR]|\|[nN]|\n)/)) {
            if (/^\|c/i.test(part)) now = `#${part.slice(4)}`
            else if (/^\|r$/i.test(part)) now = color
            else if (/^(\|n|\n)$/i.test(part)) lines.push([])
            else for (const word of part.split(/(?<= )/)) if (word) {
                const line = lines[lines.length - 1]
                const long = line.reduce((n, p) => n + g.measureText(p.text).width, 0)
                if (line.length && width > 0 && long + g.measureText(word.trimEnd()).width > width + 1) lines.push([{text: word, color: now}])
                else line.push({text: word, color: now})
            }
        }
        return lines
    }

    function text(/** @type {any} */ d, /** @type {number[]} */ [l, b, r, t]) {
        if (!d.text) return
        const high = x(d.height)
        g.font = `${high * EM}px ${fonts.get(d.font.toLowerCase()) ?? 'serif'}`
        g.textBaseline = 'middle'
        // A text area's: those seen of its lines, each in its place.
        const area = d.lines
        let lines = pieces(d.text, css(d.color), x(area ? area.wide : r - l))
        if (area) {
            const last = Math.max(Math.min(area.most, lines.length), lines.length - area.under)
            lines = lines.slice(Math.max(0, last - area.most), last)
            l += area.inset
            t -= area.inset
        }
        const step = area ? x(area.high) : high
        const [ox = 0, oy = 0] = d.offset
        const all = lines.length * high
        const top = d.v === 'JUSTIFYTOP' ? y(t) : d.v === 'JUSTIFYBOTTOM' ? y(b) - all : (y(t) + y(b)) / 2 - all / 2
        lines.forEach((line, i) => {
            const long = line.reduce((n, p) => n + g.measureText(p.text).width, 0)
            let at = (d.h === 'JUSTIFYCENTER' ? (x(l) + x(r)) / 2 - long / 2 : d.h === 'JUSTIFYRIGHT' ? x(r) - long : x(l)) + x(ox)
            const mid = top + i * step + high / 2 - x(oy)
            for (const p of line) {
                if (d.shadow) {
                    g.fillStyle = css(d.shadow)
                    g.fillText(p.text, at + x(d.shadowOffset[0] ?? 0), mid - x(d.shadowOffset[1] ?? 0))
                }
                g.fillStyle = p.color
                g.fillText(p.text, at, mid)
                at += g.measureText(p.text).width
            }
        })
    }

    /** @type {Map<string, OffscreenCanvas>} */
    const tints = new Map()
    /** A texture its colour multiplied (a bar's). */
    function tinted(/** @type {string} */ file, /** @type {ImageBitmap} */ img, /** @type {number[]} */ color) {
        const key = `${file} ${color}`
        const made = tints.get(key)
        if (made) return made
        const c = new OffscreenCanvas(img.width, img.height)
        const t = /** @type {OffscreenCanvasRenderingContext2D} */ (c.getContext('2d'))
        t.drawImage(img, 0, 0)
        t.globalCompositeOperation = 'multiply'
        t.fillStyle = css(color)
        t.fillRect(0, 0, img.width, img.height)
        t.globalCompositeOperation = 'destination-in'
        t.drawImage(img, 0, 0)
        tints.set(key, c)
        return c
    }

    const LAYERS = ['BACKGROUND', 'BORDER', 'ARTWORK', 'OVERLAY', 'HIGHLIGHT']

    /** A node's children that aren't simple frames, in the order the game
     * draws them: a control's backdrop under its text, by the levels the
     * code gives (of one level the last put there over). */
    function children(/** @type {number} */ i) {
        const order = (/** @type {any} */ n) => n.level < 0 ? 0 : /Backdrop$/.test(n.part ?? '') ? 1 : 2
        return data.nodes.map((n, k) => ({n, k})).filter(c => (c.n.parent ?? -1) === i && !c.n.simple && !c.n.under).sort((a, b) => order(a.n) - order(b.n) || (a.n.level ?? 0) - (b.n.level ?? 0) || (a.n.turn ?? 0) - (b.n.turn ?? 0) || a.k - b.k).map(c => c.k)
    }

    /** Every simple frame, as the game draws them: not as they're in each
     * other but all together, by their levels, in one by their art's
     * layers, texts over textures (of two textures of one layer the game
     * draws either first). */
    function simple() {
        const layer = (/** @type {any} */ n) => n.layer ? LAYERS.indexOf(n.layer) : 2
        const text = (/** @type {any} */ n) => Number(n.draw.kind === 'text')
        for (const n of data.nodes.filter(n => n.simple && n.rect && n.draw && shownNow(n)).sort((a, b) => a.level - b.level || layer(a) - layer(b) || text(a) - text(b))) art(n)
    }

    /** All that's drawn: the portrait, the simple frames, the others. */
    function nodes() {
        data.nodes.forEach((n, i) => {
            if (n.under && shownNow(n)) node(i)
        })
        simple()
        if (data.nodes.length && !data.nodes[0].simple) node(0)
    }

    /** What a node itself draws. */
    function art(/** @type {any} */ n) {
        if (n.rect && n.draw) {
            const d = n.draw
            const faded = d.alpha !== undefined && d.kind !== 'model'
            if (faded) {
                g.save()
                g.globalAlpha = d.alpha
            }
            if (d.kind === 'backdrop') backdrop(d, n.rect)
            else if (d.kind === 'text' && !d.lines) text(d, n.rect)
            else if (d.kind === 'texture' || d.kind === 'highlight') {
                const img = picture(d.file)
                const [l, b, r, t] = n.rect
                if (img) {
                    g.save()
                    if (d.add || d.blend === 'ADD') g.globalCompositeOperation = 'lighter'
                    const [u0 = 0, u1 = 1, v0 = 0, v1 = 1] = d.coords ?? []
                    const part = d.part ?? 1
                    g.drawImage(d.color?.length ? tinted(d.file, img, d.color) : img, u0 * img.width, v0 * img.height, (u1 - u0) * img.width * part, (v1 - v0) * img.height, x(l), y(t), x(r - l) * part, x(t - b))
                    g.restore()
                }
            } else if (d.kind === 'fill') {
                const [l, b, r, t] = n.rect
                g.fillStyle = css(d.color)
                g.fillRect(x(l), y(t), x(r - l), x(t - b))
            } else if (d.kind === 'model' && !models?.draw(g, d, n.rect, scale)) {
                const [l, b, r, t] = n.rect
                g.fillStyle = 'rgba(120,120,160,.25)'
                g.fillRect(x(l), y(t), x(r - l), x(t - b))
            }
            if (faded) g.restore()
        }
    }

    function node(/** @type {number} */ i) {
        const n = data.nodes[i]
        if (!n.shown) return
        art(n)
        // A text area's lines are over its backdrop, under its bar.
        let lines = n.rect && n.draw?.lines ? n.draw : null
        const write = () => {
            if (!lines) return
            g.save()
            g.globalAlpha = lines.alpha ?? 1
            text(lines, n.rect)
            g.restore()
            lines = null
        }
        for (const c of children(i)) {
            if (!/Backdrop$/.test(data.nodes[c].part ?? '')) write()
            node(c)
        }
        write()
    }

    /** Where the picked one is now (being dragged). */
    const place = () => (drag ? drag.now : data.nodes[picked]?.rect)

    /** A part of the screen (its models' rectangles, played) drawn again. */
    function again(/** @type {number[][]} */ rects) {
        g.save()
        g.beginPath()
        for (const [l, b, r, t] of rects) g.rect(Math.floor(x(l)), Math.floor(y(t)), Math.ceil(x(r - l)) + 1, Math.ceil(x(t - b)) + 1)
        g.clip()
        paint()
        g.restore()
    }

    function draw() {
        const box = /** @type {HTMLElement} */ (screen.parentElement).getBoundingClientRect()
        const dpr = window.devicePixelRatio || 1
        const wide = Math.max(80, Math.min(box.width - 16, (box.height - 16) * W / H))
        screen.style.width = `${wide}px`
        screen.style.height = `${wide * H / W}px`
        screen.style.left = `${(box.width - wide) / 2}px`
        screen.style.top = `${(box.height - wide * H / W) / 2}px`
        const px = Math.round(wide * dpr)
        if (screen.width !== px) {
            screen.width = px
            screen.height = Math.round(px * H / W)
        }
        scale = screen.width / W
        paint()
    }

    function paint() {
        const dpr = window.devicePixelRatio || 1
        g.fillStyle = '#20242c'
        g.fillRect(0, 0, screen.width, screen.height)
        nodes()
        g.lineWidth = dpr
        if ($('borders').checked) {
            g.strokeStyle = 'rgba(90,170,255,.45)'
            for (const n of data.nodes) if (n.rect && shownNow(n)) outline(n.rect)
        }
        const at = place()
        if (at) {
            g.strokeStyle = '#ffd24a'
            g.lineWidth = 2 * dpr
            outline(at)
            if (movable(picked)) {
                g.fillStyle = '#ffd24a'
                for (const [hx, hy] of handles(at)) g.fillRect(x(hx) - 3 * dpr, y(hy) - 3 * dpr, 6 * dpr, 6 * dpr)
            }
        }
    }

    const outline = (/** @type {number[]} */ [l, b, r, t]) => g.strokeRect(x(l), y(t), x(r - l), x(t - b))

    /** Shown, and all it's in. */
    function shownNow(/** @type {any} */ n) {
        for (let at = n; at; at = at.parent === null ? null : data.nodes[at.parent]) if (!at.shown) return false
        return true
    }

    // ---- the tree and what's picked

    function tree() {
        const root = $('tree')
        root.replaceChildren()
        const add = (/** @type {number} */ i, /** @type {number} */ deep) => {
            const n = data.nodes[i]
            // Destroyed by the code.
            if (n.gone) return
            const row = document.createElement('div')
            row.className = `row${i === picked ? ' picked' : ''}${shownNow(n) ? '' : ' hidden-frame'}${n.rect ? '' : ' nowhere'}`
            row.style.paddingLeft = `${8 + deep * 14}px`
            row.dataset.node = String(i)
            row.append(`${label(n)} `, Object.assign(document.createElement('span'), {className: 'kind', textContent: n.kind + (n.part && n.name ? ` · ${n.part}` : '')}), ...(n.moved ? [Object.assign(document.createElement('span'), {className: 'moved', textContent: ' ●', title: n.made ? 'Made by the code' : 'Moved by the code'})] : []))
            if (!n.rect) row.title = 'Nowhere\nIts points and size don\'t say where it is: the game doesn\'t draw it'
            else if (n.tip) row.title = 'A tooltip\nShown while the mouse is over its frame'
            else if (!n.shown && n.made && !n.part) row.title = 'Hidden by the code'
            else if (!n.shown) row.title = 'Hidden at first\nThe control shows it when it\'s pushed, disabled, under the mouse ...'
            root.append(row)
            data.nodes.forEach((c, k) => c.parent === i && add(k, deep + 1))
        }
        if (data.nodes.length) add(0, 0)
    }

    function pick(/** @type {number} */ i, reveal = false) {
        picked = i
        for (const r of $('tree').children) r.classList.toggle('picked', r.dataset.node === String(i))
        $('tree').querySelector('.picked')?.scrollIntoView({block: 'nearest'})
        info()
        draw()
        if (reveal && i >= 0 && data.nodes[i].own) vscode.postMessage({type: 'reveal', span: data.nodes[i].span})
    }

    /** Can the view change its place: it's this file's, it has points to
     * other frames, no control lays it out. */
    function movable(/** @type {number} */ i) {
        const n = data.nodes[i]
        // The console's: what code reaches, once there's a function for it.
        if (data.units) return !!n && !!data.moves && !!n.code && n.parent !== null && !!n.rect && n.points.length > 0
        return !!n && n.own && !n.part && !!n.rect && n.points.length > 0 && n.points.every((/** @type {any} */ p) => p.to && p.said)
    }

    /** The code that reaches it. */
    function reach(/** @type {any} */ n) {
        if (data.units) return n.code
        if (n.parent === null) {
            const simple = /^SIMPLE/i.test(n.kind)
            return simple ? `BlzCreateSimpleFrame("${n.name}", parent, 0)` : `BlzCreateFrame("${n.name}", parent, 0, 0)`
        }
        if (n.kind === 'Texture' || n.kind === 'String' || n.name) return `BlzGetFrameByName("${n.name ?? ''}", 0)`
        return null
    }

    function info() {
        const n = data.nodes[picked]
        const root = $('info')
        root.replaceChildren()
        if (!n) return data.units ? calls() : undefined
        const line = (/** @type {(string | Node)[]} */ ...parts) => {
            const l = document.createElement('div')
            l.className = 'line'
            l.append(...parts)
            root.append(l)
        }
        const dim = (/** @type {string} */ t) => Object.assign(document.createElement('span'), {className: 'dim', textContent: t})
        root.append(Object.assign(document.createElement('h3'), {textContent: `${label(n)} (${n.kind})`}))
        if (n.chain.length) line(dim('inherits'), n.chain.join(' › '))
        const field = (/** @type {number} */ v, /** @type {string} */ title, /** @type {((v: number) => void) | null} */ set) => {
            const f = Object.assign(document.createElement('input'), {value: num(v), title, disabled: !set})
            f.addEventListener('change', () => Number.isFinite(Number(f.value)) && f.value.trim() && set?.(Number(f.value)))
            return f
        }
        if (n.about) about(n.about, line, dim)
        const own = data.units ? movable(picked) : n.own && !n.part
        if (data.units && own) moved(n, line, dim)
        if (n.waits?.length) waits(n, line, dim)
        if ((n.scale ?? 1) !== 1) line(dim(`scaled ${num(n.scale)} times: its size, its points' numbers, its text too`))
        line(dim('size'), ...['Width', 'Height'].map((name, k) => field(n.size[k], `${name}${n.size[k] ? '' : ': by its points'}`, own ? v => change([], k ? [null, v] : [v, null]) : null)))
        if (n.bar && n.kind !== 'TEXTAREA') {
            const said = changed.get(barKey(n))?.said
            line(dim('value'), num(n.bar.value), dim(`from ${num(n.bar.least)} to ${num(n.bar.most)}${n.bar.step === null ? '' : n.bar.step ? ` by ${num(n.bar.step)}` : ' by 0: the mouse puts only 0 (SliderStepSize 0)'}${said !== undefined && said !== n.bar.value ? `; the code says ${num(said)}` : ''}`))
        }
        for (const p of n.points) {
            const set = own && (data.units || p.to && p.said)
            const moved = (/** @type {string} */ k) => set ? (/** @type {number} */ v) => change([{...p, [k]: v}], [null, null]) : null
            line(dim(`${p.point} to`), p.to === null ? 'the screen' : p.to || 'its control', dim(p.to === null ? '' : p.toPoint), field(p.x, 'Right, in the screen\'s 0.8', moved('x')), field(p.y, 'Up, in the screen\'s 0.6', moved('y')))
            if (p.to && p.node === null) line(dim(`"${p.to}" isn't in this frame: the game looks for it when the frame is made`))
        }
        if (n.draw?.sprite === 'model') model(n.draw, line, dim)
        else if (n.draw?.kind === 'model' && !data.units) line(dim('no model named: code says it (BlzFrameSetModel)'))
        if (!n.points.length) line(dim('no points: ' + (n.parent === null ? 'code says where it goes (here: the middle)' : 'nowhere')))
        const code = reach(n)
        if (code) line(Object.assign(document.createElement('code'), {textContent: code}))
        else if (data.units) line(dim('code can\'t reach it: no name, no origin frame'))
        else line(dim('copied by INHERITS WITHCHILDREN: code can\'t reach it by name'))
        if (data.units && code && !data.moves && n.parent !== null) line(dim('to move it here, say what moves it: "Frames by" in the bar'))
        if (!data.units && !n.own && n.name) line(dim('not this file\'s: change it where it\'s defined'))
    }

    /** The model a frame of an FDF's has, and how the game draws it. */
    function model(/** @type {any} */ d, /** @type {(...parts: (string | Node)[]) => void} */ line, /** @type {(t: string) => Node} */ dim) {
        line(dim(d.statement), Object.assign(document.createElement('code'), {textContent: d.file}))
        const a = models?.about(d)
        if (!a) return
        const warn = (/** @type {string} */ t) => line(Object.assign(document.createElement('span'), {className: 'wants', textContent: t}))
        if (a.error) return warn(a.error)
        const played = a.variants[0]?.name
        if (d.still) line(dim('a MODEL frame plays no animation: its tracks are at their last keys'))
        else if (d.part !== null) line(dim(`"${played}" at ${num(d.part * 100)}%: the bar's value when it's made, 50, between its Values`))
        else if (a.once) line(dim(`plays "${played}" once, then stays at its end`), link('Again', 'Play it from its start', () => models.replay(d)))
        else if (played) line(dim(`plays "${played}" round and round`))
        if (a.camera) {
            if (!d.view) warn('seen through its camera over the whole screen: LayerStyle "SETSVIEWPORT" keeps it in the frame')
        } else {
            line(dim('its origin is at the frame\'s bottom left corner; the frame\'s size doesn\'t change it (SpriteScale does)'))
            if (d.camera !== null) warn(`it has no camera ${d.camera}: drawn as without one`)
        }
        if (d.light) line(dim('lit by FrameSetLight: its own, or the nearest frame\'s it\'s in'))
        else if (a.lit) warn(`some of its materials are lit, and nothing lights a map's frame: the game (1.26a) draws them black${data.units ? ' (FrameSetLight, wc3-run\'s, gives it a light)' : ''}`)
    }

    const link = (/** @type {string} */ text, /** @type {string} */ title, /** @type {() => void} */ run) => {
        const b = Object.assign(document.createElement('button'), {textContent: text, title})
        b.addEventListener('click', run)
        return b
    }
    const send = (/** @type {any} */ change) => vscode.postMessage({type: 'place', change: {node: picked, ...change}})

    /** What the code does with a frame of the console's. */
    function moved(/** @type {any} */ n, /** @type {(...parts: (string | Node)[]) => void} */ line, /** @type {(t: string) => Node} */ dim) {
        const what = (/** @type {string} */ w) => n.game?.includes(w)
        if (n.moved) {
            line(dim(n.made ? 'made and set by' : 'moved by'), ...n.moved.map((/** @type {number} */ l) => link(`line ${l}`, 'Show it in the code', () => vscode.postMessage({type: 'code', line: l}))), ...n.made ? [] : [link('Put back', 'The function\'s calls for this frame taken away: the game\'s own place', () => send({back: true}))])
        }
        if (n.undone) line(Object.assign(document.createElement('span'), {className: 'wants', textContent: 'the game sets this again whenever a unit is selected: it stays only held (FrameHold), so the game\'s is shown; moved here, it\'s held'}))
        else if (what('points') && !(n.moved && data.moves.hold)) line(dim(`the game (1.26a) places it again whenever a unit is selected${n.moved ? ': without wc3-run\'s FrameHold it may not stay' : ''}`))
        if (n.kind === 'String' || n.kind === 'Texture') return
        const box = Object.assign(document.createElement('input'), {type: 'checkbox', checked: n.shown})
        box.addEventListener('change', () => send({visible: box.checked}))
        const l = document.createElement('label')
        l.append(box, 'Shown')
        line(l)
    }

    // ---- played: what the player does with the frames the code makes

    /** Done with a frame; `more`: its last value goes on. */
    const play = (/** @type {any} */ n, /** @type {string} */ act, /** @type {any} */ of = {}, more = false, quiet = false) => vscode.postMessage({type: 'play', act: {frame: n.id, act, ...of}, more, quiet})

    /** The events its triggers wait for, each made to come. */
    function waits(/** @type {any} */ n, /** @type {(...parts: (string | Node)[]) => void} */ line, /** @type {(t: string) => Node} */ dim) {
        const to = (/** @type {string} */ text, /** @type {string} */ title, /** @type {number} */ l) => link(text, title, () => vscode.postMessage({type: 'code', line: l}))
        for (const w of n.waits) line(dim(w.name), ...w.functions.map((/** @type {any} */ f) => f.line ? to(f.name.split('.').pop(), `${f.name}, line ${f.line}`, f.line) : f.name), dim('registered'), to(`line ${w.line}`, 'Where it\'s registered', w.line))
        const is = (/** @type {number[]} */ ...events) => n.waits.some((/** @type {any} */ w) => events.includes(w.event))
        const button = (/** @type {string} */ text, /** @type {string} */ act, /** @type {any} */ of = {}) => link(text, 'As the player would', () => play(n, act, of))
        const all = [
            ...is(1, 4, 7, 8) ? [button('Click', 'click')] : [], ...is(2) ? [button('Mouse over', 'over')] : [], ...is(3) ? [button('Mouse away', 'away')] : [],
            ...is(6) ? [button('Wheel up', 'wheel', {value: 120}), button('Wheel down', 'wheel', {value: -120})] : [],
            ...is(14) ? [button('Cancel', 'cancel')] : [], ...is(15) ? [button('OK', 'accept')] : [],
        ]
        if (all.length) line(...all)
        if (is(9, 16)) {
            const t = Object.assign(document.createElement('input'), {className: 'typed', placeholder: 'typed in it', value: n.typed ?? ''})
            t.addEventListener('input', () => play(n, 'text', {text: t.value}))
            t.addEventListener('keydown', e => e.key === 'Enter' && play(n, 'enter'))
            line(t)
        }
        if (is(10) && n.items) line(...n.items.map((/** @type {string} */ t, /** @type {number} */ i) => button(t, 'item', {value: i})))
    }

    /** The frame the mouse is over, as the game has it: the last drawn of
     * those it comes to (a BACKDROP is seen through, a TEXT isn't). */
    function hit(/** @type {number[]} */ p) {
        const on = (/** @type {any} */ n) => n.mouse && n.rect && inside(n.rect, p)
        const simple = data.nodes.filter(n => n.simple && on(n) && shownNow(n)).sort((a, b) => a.level - b.level).pop()
        let best = null
        const go = (/** @type {number} */ i) => {
            if (!data.nodes[i].shown) return
            if (on(data.nodes[i])) best = data.nodes[i]
            children(i).forEach(go)
        }
        if (data.nodes.length && !data.nodes[0].simple) go(0)
        return best ?? simple ?? null
    }

    /** A unit's button, of several selected. */
    const unitAt = (/** @type {number[]} */ p) => data.nodes.find(n => n.unit !== undefined && n.rect && inside(n.rect, p) && shownNow(n))

    /** A button of the command card there. */
    const commandAt = (/** @type {number[]} */ p) => data.nodes.find(n => n.about?.id && n.rect && inside(n.rect, p) && shownNow(n))
    /** Which it is: two items may be of one type. */
    const buttonOf = (/** @type {any} */ n) => n.about.slot === undefined ? n.about.id : `slot ${n.about.slot}`
    /** What an order's to be pointed at: asked in the panel. */
    /** (`S`: a slot of the inventory; `act`: `slot`, an item's, not an order.) */
    /** @type {{id: string, name: string, asks: string, act?: string} | null} */
    let aim = null
    const order = (/** @type {string} */ text, act = 'command') => {
        aim = null
        tell({act, text})
    }
    function aimed(/** @type {typeof aim} */ a) {
        aim = a
        pick(-1)
    }

    /** A button of the card clicked by the player: its menu, its order
     * (`other`: the right button, cast by itself or not). */
    function commanded(/** @type {any} */ n, /** @type {boolean} */ other) {
        const a = n.about
        // An item's: used, or (the right one) taken up to be put elsewhere;
        // one taken up is put in the slot clicked.
        if (a.kind === 'item') {
            if (aim?.asks.includes('S') && !other) return order(`${aim.id} s${a.slot}`, 'slot')
            if (other) return aimed({id: `drop ${a.slot}`, name: `Put ${a.name}`, asks: 'PTS', act: 'slot'})
            if (a.used === null) return say(`${a.name}: nothing to use`)
            if (a.used) return aimed({id: `use ${a.slot}`, name: a.name, asks: a.used, act: 'slot'})
            return order(`use ${a.slot}`, 'slot')
        }
        if (a.opens !== null && a.opens !== undefined) return other ? undefined : vscode.postMessage({type: 'card', card: a.opens})
        if (a.wants?.length) return say(`${a.name}: needs ${a.wants.join(', ')}`)
        if (a.passive) return say(`${a.name}: passive`)
        if (data.card === 'skills') return say(`${a.name}: learnt by the code here (SelectHeroSkill)`)
        if (other) return a.auto ? order(`${a.id}!`) : undefined
        if (a.asks) return aimed({id: a.id, name: a.name.replace(/^Cmd/, ''), asks: a.asks})
        order(a.id)
    }

    const playing = () => !!data.moves && !!$('play')?.checked
    /** The frames (`id`) the button went down on, the mouse is over. */
    let pressed = null
    /** The unit whose button of the panel it went down on. */
    /** @type {number | null} */
    let face = null
    /** The card's button it went down on, by which of its own. */
    /** @type {{id: string, other: boolean} | null} */
    let down = null
    /** @type {string | null} */
    let over = null
    const waitsFor = (/** @type {any} */ n, /** @type {number[]} */ ...events) => n?.waits?.some((/** @type {any} */ w) => events.includes(w.event))

    function hover(/** @type {number[]} */ p) {
        const n = hit(p)
        screen.style.cursor = barAt(p) >= 0 || unitAt(p) || commandAt(p) || waitsFor(n, 1, 4, 7, 8) || n?.button !== undefined ? 'pointer' : ''
        if ((n?.id ?? null) === over) return
        const was = data.nodes.find(o => o.id === over)
        over = n?.id ?? null
        if (waitsFor(was, 3)) play(was, 'away')
        if (waitsFor(n, 2)) play(n, 'over')
    }

    function released(/** @type {number[]} */ p) {
        const n = hit(p)
        const on = pressed !== null && n?.id === pressed
        pressed = null
        if (!on) return
        // A dialog's.
        if (n.button !== undefined) return tell({act: 'button', value: n.button})
        if (waitsFor(n, 1, 4, 7, 8) || /CHECKBOX/i.test(n.kind)) play(n, 'click')
        // Typed in, its item chosen: in the panel.
        else if (waitsFor(n, 9, 10, 16)) pick(data.nodes.indexOf(n))
        else say(`${label(n)}: no trigger waits for its click`)
    }

    const short = (/** @type {number} */ v) => String(Math.round(v * 1000) / 1000)
    /** The time gone on. */
    const wait = (/** @type {number} */ value) => vscode.postMessage({type: 'play', act: {frame: '', act: 'time', value}})
    /** The clock run: as much as there's been, while a timer's to fire, a unit's life or mana to come back. */
    let since = 0
    setInterval(() => {
        const now = performance.now()
        if ($('run')?.checked && (data.moves?.timers?.length || data.moves?.mends) && since) wait((now - since) / 1000)
        since = now
    }, 100)

    /** What the player did (the function's own events aside). */
    const acts = () => (data.moves?.played ?? []).filter((/** @type {any} */ p) => p.act !== 'start')

    /** What one thing done came to. */
    function came(/** @type {any} */ p) {
        const did = p.did ? p.did : p.act === 'time' ? `${num(p.value)} s` : p.act === 'start' ? 'the function itself' : `${p.frame}: ${p.act}${p.act === 'value' || p.act === 'item' || p.act === 'wheel' ? ` ${num(p.value)}` : ''}${p.act === 'text' ? ` "${p.text}"` : ''}`
        const ran = p.ran.map((/** @type {any} */ r) => `${r.event}: ${r.functions.map((/** @type {any} */ f) => f.name.split('.').slice(-2).join('.')).join(', ') || 'a trigger with no function'}${r.times ? ` ×${r.times}` : ''}${r.why ? ` (not run: ${r.why})` : ''}`)
        return `${did}${p.why ? ` (${p.why})` : ''}${ran.length ? ` → ${ran.join('; ')}` : p.why ? '' : p.act === 'time' ? ' → no timer fired' : ' → no trigger run'}`
    }

    /** Done with no frame: a key, chat, a dialog's button, an event made to come. */
    const tell = (/** @type {any} */ act) => vscode.postMessage({type: 'play', act: {frame: '', ...act}})

    /** The dialogs shown, the events of no frame: what makes each come. */
    function told(/** @type {HTMLElement} */ root) {
        const line = (/** @type {(string | Node)[]} */ ...parts) => {
            const e = Object.assign(document.createElement('div'), {className: 'line'})
            e.append(...parts)
            root.append(e)
            return e
        }
        const dim = (/** @type {string} */ text) => Object.assign(document.createElement('span'), {className: 'dim', textContent: text})
        for (const d of data.moves.dialogs) line(Object.assign(dim('Dialog'), {title: 'In a game of one player its time stands while a dialog is shown'}), d.message, ...d.buttons.map((/** @type {any} */ b) => link(b.text, 'Its button clicked', () => tell(b.act))))
        const events = data.moves.events
        if (events.some((/** @type {any} */ e) => e.act?.act === 'chat')) {
            const t = Object.assign(document.createElement('input'), {className: 'typed', placeholder: 'chat: typed, Enter'})
            t.style.width = '100%'
            t.addEventListener('keydown', e => {
                if (e.key !== 'Enter' || !t.value) return
                tell({act: 'chat', text: t.value})
                t.value = ''
            })
            line(t)
        }
        for (const e of events) {
            const names = e.functions.map((/** @type {any} */ f) => f.name.split('.').slice(-2).join('.')).join(', ') || 'a trigger with no function'
            const what = e.act?.act === 'event' ? 'It comes, of the unit it\'s registered for, or the one selected (if it\'s the player\'s it\'s for)' : 'As the player would'
            const whose = e.players > 1 ? `, ${e.players} players` : e.player !== null && e.player !== data.viewer ? `, player ${e.player + 1}` : ''
            line(link(`line ${e.line}`, 'Show it in the code', () => vscode.postMessage({type: 'code', line: e.line})), e.act && !(e.act.act === 'chat' && !e.act.text) ? link(e.name, what, () => tell(e.act)) : e.name, dim(`${whose} → ${names}`.replace(/^, /, '')))
        }
    }

    /** The units selected, each let go by its ×; one more with them. */
    function selected(/** @type {HTMLElement} */ root) {
        const e = Object.assign(document.createElement('div'), {className: 'line selected'})
        const name = (/** @type {number} */ i) => data.units.find((/** @type {any} */ u) => u.index === i)?.name ?? '?'
        e.append(Object.assign(document.createElement('span'), {className: 'dim', textContent: data.group.length ? 'Selected' : 'No one selected'}))
        for (const i of data.group) e.append(...data.group.length > 1 ? [link(name(i), 'Its button in the panel clicked: its kind\'s turn (Tab: the next\'s), then it alone', () => tell({act: 'turn', value: i})), link('×', 'Let go (Shift and a click on it)', () => tell({act: 'add', value: i}))] : [name(i)])
        if (data.group.length && data.group.length < 12) {
            const more = Object.assign(document.createElement('select'), {title: 'One more selected with them (Shift and a click on it)'})
            more.append(new Option('and with them…', ''), ...data.units.filter((/** @type {any} */ u) => u.player === data.viewer && !data.group.includes(u.index)).map((/** @type {any} */ u) => new Option(`${u.name} (${u.id}) at ${Math.round(u.x)}, ${Math.round(u.y)}`, String(u.index))))
            more.addEventListener('change', () => tell({act: 'add', value: Number(more.value)}))
            e.append(more)
        }
        if (data.group.some((/** @type {number} */ i) => data.units.find((/** @type {any} */ u) => u.index === i)?.player === data.viewer)) e.append(link('right click…', 'Those selected ordered by a right click: to a place, on a unit', () => aimed({id: 'CmdSmart', name: 'Right click', asks: 'PT'})))
        root.append(e)
        if (aim) aiming(root, aim)
    }

    /** An order's target asked: a unit, a place. */
    function aiming(/** @type {HTMLElement} */ root, /** @type {{id: string, name: string, asks: string, act?: string}} */ a) {
        const e = Object.assign(document.createElement('div'), {className: 'line selected aim'})
        e.append(Object.assign(document.createElement('span'), {textContent: `${a.name}:`}))
        if (a.asks.includes('T')) {
            const on = Object.assign(document.createElement('select'), {title: 'The unit it\'s pointed at'})
            on.append(new Option('on a unit…', ''), ...data.units.map((/** @type {any} */ u) => new Option(`${u.name} (${u.id}) of ${u.player + 1} at ${Math.round(u.x)}, ${Math.round(u.y)}`, String(u.index))))
            on.addEventListener('change', () => order(`${a.id} u${on.value}`, a.act))
            e.append(on)
        }
        if (a.asks.includes('P')) {
            const to = Object.assign(document.createElement('input'), {className: 'place', placeholder: 'x, y', title: 'The place it\'s pointed at; Enter'})
            to.addEventListener('keydown', k => {
                k.stopPropagation()
                const p = to.value.split(/[\s,]+/).filter(Boolean).map(Number)
                if (k.key !== 'Enter') return
                if (p.length !== 2 || p.some(isNaN)) return say('a place: x, y')
                order(`${a.id} ${p[0]} ${p[1]}`, a.act)
            })
            e.append(to)
        }
        if (a.asks.includes('S')) {
            const to = Object.assign(document.createElement('select'), {title: 'The slot it\'s moved to (or a click on an item there)'})
            to.append(new Option('in a slot…', ''), ...[0, 1, 2, 3, 4, 5].map(i => new Option(`slot ${i + 1}`, String(i))))
            to.addEventListener('change', () => order(`${a.id} s${to.value}`, a.act))
            e.append(to)
        }
        e.append(link('×', 'Not ordered', () => aimed(null)))
        root.append(e)
    }

    /** The keys the game tells of, with "Play": their events, down and up. */
    const KEYS = /** @type {Record<string, number[]>} */ ({Escape: [17], ArrowLeft: [261, 262], ArrowRight: [263, 264], ArrowDown: [265, 266], ArrowUp: [267, 268]})
    function pushed(/** @type {KeyboardEvent} */ e) {
        if (playing() && e.key === 'Tab' && data.group?.length > 1) {
            e.preventDefault()
            if (e.type === 'keydown') tell({act: 'next'})
            return true
        }
        if (!playing() || !KEYS[e.key]) return false
        e.preventDefault()
        const event = KEYS[e.key][e.type === 'keyup' ? 1 : 0]
        if (event && !e.repeat) {
            if (data.moves.events.some((/** @type {any} */ o) => o.act?.act === 'key' && o.act.value === event)) tell({act: 'key', value: event})
            else if (e.type === 'keydown') say(`${e.key}: no trigger waits for it`)
        }
        return true
    }

    /** What the function does here, none picked: its calls, what isn't known. */
    function calls() {
        const root = $('info')
        if (!data.moves) return
        const row = (/** @type {number} */ l, /** @type {string} */ text, /** @type {string} */ name) => {
            const e = Object.assign(document.createElement('div'), {className: 'line'})
            e.append(link(`line ${l}`, 'Show it in the code', () => vscode.postMessage({type: 'code', line: l})), Object.assign(document.createElement('span'), {className: name, textContent: text}))
            root.append(e)
        }
        selected(root)
        told(root)
        const start = data.moves.played.some((/** @type {any} */ p) => p.act === 'start') ? 0 : 1
        data.moves.played.forEach((/** @type {any} */ p, /** @type {number} */ i) => {
            const f = p.ran.flatMap((/** @type {any} */ r) => r.functions).find((/** @type {any} */ f) => f.line)
            if (f) row(f.line, `${i + start}. ${came(p)}`, '')
            else root.append(Object.assign(document.createElement('div'), {className: 'line dim', textContent: `${i + start}. ${came(p)}`}))
        })
        for (const t of data.moves.timers) row(t.line, `in ${short(t.in)} s${t.every ? `, every ${short(t.every)}` : ''}${t.wait ? ', its wait over' : ''}: ${t.functions.map((/** @type {any} */ f) => f.name.split('.').slice(-2).join('.')).join(', ')}`, '')
        for (const n of data.moves.notes) row(n.line, n.message, 'wants')
        for (const c of data.moves.calls) {
            if (c.undone) row(c.line, 'not held: the game sets it again whenever a unit is selected', 'wants')
            else if (c.node === null) row(c.line, `${c.code}: not in this unit's console`, 'dim')
        }
        if (!root.childElementCount) root.append(Object.assign(document.createElement('div'), {className: 'line dim', textContent: data.moves.calls.length || data.nodes.some(n => n.made) ? 'All its calls are shown here. Pick a frame and drag it (Alt: from over what\'s in it).' : 'It moves nothing yet. Pick a frame and drag it (Alt: from over what\'s in it).'}))
    }

    /** What a console's button is for: the object, its tips, what it
     * lacks, the menu it opens. */
    function about(/** @type {any} */ a, /** @type {(...parts: (string | Node)[]) => void} */ line, /** @type {(t: string) => Node} */ dim) {
        line(dim(a.kind), Object.assign(document.createElement('code'), {textContent: a.id}))
        const said = (/** @type {string} */ t) => t.replace(/\|c[0-9a-f]{8}|\|r/gi, '').replace(/\|n/gi, '\n')
        if (a.tip) line(said(a.tip))
        if (a.uber) line(Object.assign(document.createElement('span'), {className: 'dim tip', textContent: said(a.uber)}))
        if (a.place) line(dim('Buttonpos'), a.place.join(','))
        for (const w of a.wants ?? []) line(Object.assign(document.createElement('span'), {className: 'wants', textContent: `needs ${w}`}))
        if (a.opens !== null && a.opens !== undefined) {
            const b = Object.assign(document.createElement('button'), {textContent: a.opens ? 'Open its menu' : 'Back to its commands', title: 'Or a double click on the button'})
            b.addEventListener('click', () => vscode.postMessage({type: 'card', card: a.opens}))
            line(b)
        }
    }

    /** The map's units to pick, by their players. */
    function units() {
        /** @type {Map<number, HTMLOptGroupElement>} */
        const players = new Map()
        data.units.forEach((/** @type {any} */ u) => {
            let group = players.get(u.player)
            if (!group) {
                const name = u.player < 12 ? `Player ${u.player + 1}` : ({12: 'Neutral Hostile', 15: 'Neutral Passive', 24: 'Neutral Hostile', 27: 'Neutral Passive'}[/** @type {12} */ (u.player)] ?? `Player ${u.player + 1}`)
                group = Object.assign(document.createElement('optgroup'), {label: u.player === data.viewer ? `${name} (the one looking)` : name})
                players.set(u.player, group)
            }
            group.append(Object.assign(document.createElement('option'), {value: String(u.index), textContent: `${u.name} (${u.id}) at ${Math.round(u.x)}, ${Math.round(u.y)}`, selected: u.index === data.picked}))
        })
        // (The code has let it go, or it's dead.)
        const none = data.picked === null && data.units.length ? [Object.assign(document.createElement('option'), {value: '', textContent: 'no one selected', disabled: true, selected: true})] : []
        $('frame').replaceChildren(...none, ...[...players].sort(([a], [b]) => Number(b === data.viewer) - Number(a === data.viewer) || a - b).map(([, g]) => g))
        $('race').value = data.race
    }

    /** The picked one's place changed in the text. */
    function change(/** @type {any[]} */ points, /** @type {(number | null)[]} */ size) {
        const n = data.nodes[picked]
        if (data.units) return send({points: points.map(p => ({point: p.point, x: p.x, y: p.y})), size})
        vscode.postMessage({type: 'place', change: {at: n.span.slice(0, 2), points: points.map(p => ({point: p.point, to: p.to, toPoint: p.toPoint, x: p.x, y: p.y})), size}})
    }

    // ---- the mouse

    /** The handles of a rectangle: where, and the sides each holds (left, bottom, right, top). */
    function handles(/** @type {number[]} */ [l, b, r, t]) {
        const [cx, cy] = [(l + r) / 2, (b + t) / 2]
        return /** @type {[number, number, number[]][]} */ ([[l, t, [1, 0, 0, 1]], [cx, t, [0, 0, 0, 1]], [r, t, [0, 0, 1, 1]], [l, cy, [1, 0, 0, 0]], [r, cy, [0, 0, 1, 0]], [l, b, [1, 1, 0, 0]], [cx, b, [0, 1, 0, 0]], [r, b, [0, 1, 1, 0]]])
    }

    /** The mouse in the game's units. */
    function at(/** @type {MouseEvent} */ e) {
        const r = screen.getBoundingClientRect()
        return [(e.clientX - r.left) / r.width * W, H - (e.clientY - r.top) / r.height * H]
    }

    const inside = (/** @type {number[]} */ [l, b, r, t], /** @type {number[]} */ [px, py]) => px >= l && px <= r && py >= b && py <= t

    /** The frame under the mouse: the smallest shown there, a control for its parts. */
    function under(/** @type {number[]} */ p) {
        let best = -1
        let area = Infinity
        data.nodes.forEach((n, i) => {
            if (!n.rect || !shownNow(n) || !inside(n.rect, p)) return
            // The console's: what code can reach, not a button's icon.
            if (data.units && !n.code) return
            const a = (n.rect[2] - n.rect[0]) * (n.rect[3] - n.rect[1])
            if (a <= area && !(n.part && n.parent !== null)) [best, area] = [i, a]
        })
        return best
    }

    // ---- values by the mouse: sliders, text areas (the code's as it is)

    /** What the mouse changed: what the code said then, what it is now. */
    /** @type {Map<string, {said: number, now: number}>} */
    const changed = new Map()
    const barKey = (/** @type {any} */ n) => {
        const name = (/** @type {any} */ n) => n.code ?? n.name
        return `${name(n)} ${data.nodes.filter(o => o.bar && name(o) === name(n)).indexOf(n)}`
    }

    /** A value put, its thumb there (a text area's: its lines too). */
    function put(/** @type {any} */ n, /** @type {number} */ value) {
        const {least, most, thumb, upright} = n.bar
        const k = upright ? 1 : 0
        const [of, bar] = [data.nodes[thumb], data.nodes[data.nodes[thumb].parent]].map(n => n.rect)
        if (of && bar) {
            const by = (value - n.bar.value) / (most - least) * ((bar[k + 2] - bar[k]) - (of[k + 2] - of[k]))
            const move = (/** @type {number} */ i) => {
                const r = data.nodes[i].rect
                if (r) data.nodes[i].rect = r.map((/** @type {number} */ v, /** @type {number} */ j) => j % 2 === k ? v + by : v)
                data.nodes.forEach((c, j) => c.parent === i && move(j))
            }
            move(thumb)
        }
        n.bar.value = value
        if (n.draw?.lines) n.draw.lines.under = Math.trunc(value)
    }

    /** What the mouse changed put again, unless the code's said another. */
    function putAgain() {
        for (const n of data.nodes) {
            const was = n.bar && changed.get(barKey(n))
            if (!was) continue
            if (was.said !== n.bar.value || !(n.bar.most > n.bar.least)) changed.delete(barKey(n))
            else put(n, Math.max(n.bar.least, Math.min(n.bar.most, was.now)))
        }
    }

    /** What was turned with nothing waiting for it told once it's done. */
    let settling = 0
    function settle() {
        clearTimeout(settling)
        settling = setTimeout(() => pulled >= 0 ? settle() : vscode.postMessage({type: 'follow'}), 200)
    }

    /** A value by the mouse, in its least and most. */
    function turnTo(/** @type {any} */ n, /** @type {number} */ to) {
        const value = Math.max(n.bar.least, Math.min(n.bar.most, to))
        if (value === n.bar.value) return
        const key = barKey(n)
        // The code asks for it, so it's done there too; a pull is of one
        // value (its first says what was).
        if (data.moves && n.id) {
            const heard = n.waits?.length > 0
            play(n, 'value', {value, ...pulling === n.id ? {} : {was: n.bar.value}}, pulling === n.id && !heard || n.kind === 'TEXTAREA', !heard)
            if (!heard) settle()
            if (pulled >= 0) pulling = n.id
        }
        changed.set(key, {said: changed.get(key)?.said ?? n.bar.value, now: value})
        put(n, value)
        if (data.nodes[picked] === n) info()
        draw()
    }

    /** What's being pulled: its node, -1 nothing. */
    let pulled = -1
    /** Whose value is told as it's pulled (`id`). */
    /** @type {string | null} */
    let pulling = null
    /** What's there to be pulled: a thumb, a text area's bar (a slider
     * itself is picked and moved), -1 nothing. */
    const barAt = (/** @type {number[]} */ p) => data.nodes.findLastIndex(n => {
        if (!n.bar || !(n.bar.most > n.bar.least)) return false
        const thumb = data.nodes[n.bar.thumb]
        return shownNow(thumb) && (n.kind === 'TEXTAREA' ? [thumb, data.nodes[thumb.parent]] : [thumb]).some(b => b.rect && inside(b.rect, p))
    })
    /** As the game's: the value where the mouse is along the bar, wherever
     * the thumb's held, at its step's multiples. */
    function pull(/** @type {number[]} */ p) {
        const n = data.nodes[pulled]
        const {least, most, step, thumb, upright, whole} = n.bar
        const k = upright ? 1 : 0
        const [of, bar] = [data.nodes[thumb], data.nodes[data.nodes[thumb].parent]].map(n => n.rect)
        const run = (bar[k + 2] - bar[k]) - (whole ? 0 : of[k + 2] - of[k])
        if (!(run > 0)) return
        const value = least + (p[k] - bar[k]) / run * (most - least)
        turnTo(n, step === null ? value : step ? Math.round(value / step) * step : 0)
    }

    /** A line a notch, as the game's; a trackpad's small turns together. */
    let turned = 0
    screen.addEventListener('wheel', e => {
        const p = at(e)
        const n = data.nodes.findLast(n => n.rect && n.draw?.lines && n.bar?.most > 0 && shownNow(n) && inside(n.rect, p))
        const on = playing() ? hit(p) : null
        if (waitsFor(on, 6)) {
            e.preventDefault()
            return play(on, 'wheel', {value: e.deltaY < 0 ? 120 : -120})
        }
        if (!n) return
        e.preventDefault()
        turned -= e.deltaMode ? Math.sign(e.deltaY) * 40 : e.deltaY
        const lines = Math.trunc(turned / 40)
        turned -= lines * 40
        // (A mouse's notch is 100 or so in one turn.)
        if (lines) turnTo(n, n.draw.lines.under + (Math.abs(e.deltaY) >= 100 ? Math.sign(lines) : lines))
    }, {passive: false})

    function held(/** @type {number[]} */ p) {
        const r = place()
        if (!r || !movable(picked)) return null
        const near = 6 * (window.devicePixelRatio || 1) / scale
        return handles(r).find(([hx, hy]) => Math.abs(hx - p[0]) <= near && Math.abs(hy - p[1]) <= near)?.[2] ?? null
    }

    screen.addEventListener('mousedown', e => {
        const p = at(e)
        // (The right one is the card's.)
        if (e.button === 2 && playing()) {
            const c = commandAt(p)
            down = c ? {id: buttonOf(c), other: true} : null
        }
        if (e.button) return
        const hold = playing() ? null : held(p)
        pulled = hold ? -1 : barAt(p)
        if (pulled >= 0) {
            // (A slider's value is told beside.)
            if (data.nodes[pulled].kind !== 'TEXTAREA' && pulled !== picked && !playing()) pick(pulled)
            pull(p)
            screen.focus()
            return
        }
        if (playing()) {
            pressed = hit(p)?.id ?? null
            face = pressed === null ? unitAt(p)?.unit ?? null : null
            const c = pressed === null && commandAt(p)
            down = c ? {id: buttonOf(c), other: false} : null
            return
        }
        if (!hold) {
            const r = place()
            // The picked one again, when it's what's dragged (what's in it picked by a click).
            const i = under(p)
            if (!(r && inside(r, p) && e.altKey)) pick(i, true)
        }
        const r = place()
        if (movable(picked) && r) drag = {from: p, hold: hold ?? [1, 1, 1, 1], rect: r, now: r, moved: false}
        screen.focus()
    })
    screen.addEventListener('dblclick', e => {
        const opens = data.nodes[under(at(e))]?.about?.opens
        if (opens !== undefined && opens !== null) vscode.postMessage({type: 'card', card: opens})
    })
    screen.addEventListener('contextmenu', e => {
        if (playing()) e.preventDefault()
    })
    window.addEventListener('mousemove', e => {
        const p = at(e)
        if (pulled >= 0) return pull(p)
        if (playing()) return hover(p)
        if (!drag) {
            const hold = held(p)
            screen.style.cursor = !hold && barAt(p) >= 0 ? 'pointer' : hold ? (hold[0] + hold[2] && hold[1] + hold[3] ? (hold[0] === hold[3] ? 'nwse-resize' : 'nesw-resize') : hold[0] + hold[2] ? 'ew-resize' : 'ns-resize') : ''
            return
        }
        const by = [p[0] - drag.from[0], p[1] - drag.from[1]]
        drag.now = drag.rect.map((v, k) => v + drag.hold[k] * by[k % 2])
        drag.moved = drag.moved || Math.hypot(...by) * scale > 3
        if (drag.moved) draw()
    })
    window.addEventListener('mouseup', e => {
        if (face !== null && unitAt(at(e))?.unit === face) tell({act: 'turn', value: face})
        face = null
        const c = down && commandAt(at(e))
        if (c && buttonOf(c) === down?.id) commanded(c, !!down?.other)
        down = null
        if (pressed !== null && pulled < 0) released(at(e))
        pulled = -1
        pulling = null
        const d = drag
        drag = null
        if (d?.moved) to(d.rect, d.now)
    })

    const POINTS = ['TOPLEFT', 'TOP', 'TOPRIGHT', 'LEFT', 'CENTER', 'RIGHT', 'BOTTOMLEFT', 'BOTTOM', 'BOTTOMRIGHT']

    /** The picked one from a rectangle to another: each of its points by
     * as much as it goes, its size where its points don't say it. */
    function to(/** @type {number[]} */ was, /** @type {number[]} */ now) {
        const n = data.nodes[picked]
        const where = (/** @type {number[]} */ [l, b, r, t], /** @type {string} */ point) => {
            const i = POINTS.indexOf(point)
            return [[l, (l + r) / 2, r][i % 3], [t, (t + b) / 2, b][Math.floor(i / 3)]]
        }
        const round = (/** @type {number} */ v) => Math.round(v * 10000) / 10000
        // A scaled frame's numbers are as many times less; not a place on the screen.
        const by = (/** @type {any} */ p) => p.to === null ? 1 : n.scale ?? 1
        const points = n.points.map((/** @type {any} */ p) => {
            const [a, b] = [where(was, p.point), where(now, p.point)]
            return {...p, x: Math.abs(b[0] - a[0]) < 1e-7 ? p.x : round(p.x + (b[0] - a[0]) / by(p)), y: Math.abs(b[1] - a[1]) < 1e-7 ? p.y : round(p.y + (b[1] - a[1]) / by(p))}
        }).filter((/** @type {any} */ p, /** @type {number} */ i) => p.x !== n.points[i].x || p.y !== n.points[i].y)
        const size = [0, 1].map(k => {
            const long = now[k + 2] - now[k]
            const sides = new Set(n.points.map((/** @type {any} */ p) => k ? Math.floor(POINTS.indexOf(p.point) / 3) : POINTS.indexOf(p.point) % 3))
            return sides.size < 2 && Math.abs(long - (was[k + 2] - was[k])) > 1e-6 ? Math.max(0.001, round(Math.abs(long) / (n.scale ?? 1))) : null
        })
        if (points.length || size.some(s => s !== null)) change(points, size)
        draw()
    }

    screen.addEventListener('keyup', pushed)
    screen.addEventListener('keydown', e => {
        if (pushed(e)) return
        const step = e.shiftKey ? 0.01 : 0.001
        const by = {ArrowLeft: [-step, 0], ArrowRight: [step, 0], ArrowUp: [0, step], ArrowDown: [0, -step]}[e.key]
        const r = place()
        if (by && r && movable(picked)) {
            e.preventDefault()
            to(r, r.map((v, k) => v + by[k % 2]))
        } else if (e.key === 'Escape') pick(-1)
        else if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 'z') {
            e.preventDefault()
            vscode.postMessage({type: e.shiftKey ? 'redo' : 'undo'})
        }
    })

    $('tree').addEventListener('click', (/** @type {MouseEvent} */ e) => {
        const row = /** @type {HTMLElement} */ (e.target).closest('.row')
        if (row) pick(Number(/** @type {HTMLElement} */ (row).dataset.node), true)
    })
    $('frame').addEventListener('change', () => vscode.postMessage({type: 'show', frame: $('frame').value}))
    $('race').addEventListener('change', () => vscode.postMessage({type: 'race', race: $('race').value}))
    $('mover')?.addEventListener('change', () => {
        const o = $('mover').selectedOptions[0].dataset
        vscode.postMessage({type: 'mover', file: o.file, name: o.name, make: !!o.make})
    })
    $('next')?.addEventListener('click', () => data.moves?.timers?.length && wait(data.moves.timers[0].in))
    $('over')?.addEventListener('click', () => vscode.postMessage({type: 'over'}))
    // Turned on: what's done is told where a frame's picked otherwise.
    $('play')?.addEventListener('change', () => pick(-1))
    $('code')?.addEventListener('click', () => vscode.postMessage({type: 'code'}))
    $('borders').addEventListener('change', draw)
    $('hour')?.addEventListener('input', () => models?.setHour(Number($('hour').value)))
    new ResizeObserver(draw).observe(/** @type {Element} */ (screen.parentElement))

    /** The deepest node of this file the text's cursor is in. */
    function inText(/** @type {number[]} */ [line, col]) {
        let best = -1
        data.nodes.forEach((n, i) => {
            const [l, c, el, ec] = n.span
            if (n.own && (line > l || line === l && col >= c) && (line < el || line === el && col <= ec)) best = i
        })
        return best
    }

    // What's clicked beside stays under the mouse till it's let go.
    let holding = false
    /** @type {any} */
    let kept = null
    document.querySelector('.side')?.addEventListener('mousedown', () => holding = true)
    window.addEventListener('mouseup', () => {
        holding = false
        const m = kept
        kept = null
        if (m) setTimeout(() => window.postMessage(m))
    })

    window.addEventListener('message', async ({data: m}) => {
        if (holding && m.type === 'frames') {
            kept = {...m, anew: m.anew || kept?.anew}
            return
        }
        switch (m.type) {
            case 'frames': {
                // The same one picked still: by its place in the tree of the same frame.
                const same = m.data.shown === data.shown && m.data.picked === data.picked && m.data.card === data.card && data.nodes[picked]?.name === m.data.nodes[picked]?.name
                // What's pulled stays so, at its value now.
                const hand = pulling === null ? null : data.nodes[pulled]?.bar?.value
                const done = acts().length
                data = {textures: [], fonts: [], ...m.data}
                pulled = pulling === null ? -1 : data.nodes.findIndex(n => n.id === pulling && n.bar)
                if (pulled < 0) pulling = null
                putAgain()
                if (pulled >= 0 && data.nodes[pulled].bar.value !== hand) put(data.nodes[pulled], hand)
                if ($('hour') && typeof data.moves?.hour === 'number') {
                    $('hour').value = String(Math.round(data.moves.hour * 100) / 100)
                    models?.setHour(data.moves.hour)
                }
                if ($('next')) {
                    const first = data.moves?.timers?.[0]
                    $('next').hidden = !first
                    if (first) {
                        $('next').textContent = `Next ${first.wait ? 'wait' : 'timer'}: ${short(first.in)} s`
                        $('next').title = `The time put on to it: ${first.functions.map((/** @type {any} */ f) => f.name).join(', ')}\nIt's ${short(data.moves.time)} s now`
                    }
                }
                if ($('over')) {
                    const all = acts()
                    $('over').hidden = !all.length
                    $('over').textContent = `Start over (${all.length})`
                    if (all.length > done) queueMicrotask(() => say(came(all.at(-1))))
                }
                models?.set(data.nodes, m.anew)
                if (data.units) units()
                else $('frame').replaceChildren(...data.frames.map(f => Object.assign(document.createElement('option'), {value: f.name, textContent: `${f.name} (${f.kind})`, selected: f.name === data.shown})))
                // The map's own pictures may be others now.
                if (m.anew) for (const of of [textures, tints]) of.clear()
                for (const t of data.textures) if (!textures.has(t)) {
                    textures.set(t, null)
                    vscode.postMessage({type: 'texture', file: t})
                }
                for (const f of data.fonts) if (!fonts.has(f)) {
                    fonts.set(f, null)
                    vscode.postMessage({type: 'font', file: f})
                }
                if (data.units) {
                    say(data.problems[0] ? `${data.problems[0].message}${data.problems.length > 1 ? ` (and ${data.problems.length - 1} more)` : ''}` : '', true)
                    $('said').title = data.problems.map(p => p.message).join('\n')
                } else if (data.problems.length) say(`line ${data.problems[0].span[0]}: ${data.problems[0].message}${data.problems.length > 1 ? ` (and ${data.problems.length - 1} more)` : ''}`, true)
                else say(data.nodes.length ? '' : 'no frames in this file')
                tree()
                const typed = /** @type {any} */ (document.activeElement?.className === 'typed' ? document.activeElement : null)
                if (data.units) pick(same ? picked : -1)
                const anew = typed && $('info').querySelector('.typed')
                if (anew) {
                    anew.value = typed.value
                    anew.focus()
                    anew.setSelectionRange(typed.selectionStart, typed.selectionEnd)
                }
                else pick(m.cursor ? inText(m.cursor) : same ? picked : data.nodes.length ? 0 : -1)
                break
            }
            case 'movers': {
                const option = (/** @type {string} */ text, /** @type {any} */ of, selected = false) => {
                    const o = Object.assign(document.createElement('option'), {textContent: text, selected})
                    Object.assign(o.dataset, of)
                    return o
                }
                $('mover').replaceChildren(option('nothing: the game\'s places', {}, !m.mover), ...m.list.map((/** @type {any} */ f) => option(`${f.name} (${f.at})`, {file: f.file, name: f.name}, f.file === m.mover?.file && f.name === m.mover?.name)), option('a new function…', {make: '1'}))
                $('code').disabled = !m.mover
                break
            }
            case 'cursor': {
                const i = inText(m.at)
                if (i >= 0 && i !== picked && !drag) pick(i)
                break
            }
            case 'texture':
                if (m.data) textures.set(m.file, await createImageBitmap(new Blob([m.data], {type: 'image/png'})))
                draw()
                break
            case 'font':
                if (m.data) {
                    const family = `game${fonts.size}${m.file.replace(/\W/g, '')}`
                    document.fonts.add(await new FontFace(family, new Uint8Array(m.data).buffer).load())
                    fonts.set(m.file, family)
                }
                draw()
                break
            case 'sprite':
                models?.got(m)
                if (data.nodes[picked]?.draw?.sprite === 'model') info()
                break
            case 'error':
                say(m.message, true)
                break
            // For the tests: the clock's hour set.
            case 'hour':
                $('hour').value = m.hour
                models?.setHour(m.hour)
                break
            // For the tests: a frame picked by its name, dragged by as much.
            case 'test': {
                const i = data.nodes.findIndex(n => m.command ? n.about?.id === m.command : m.face !== undefined ? n.unit === m.face : m.code ? n.code === m.code : n.name === m.name)
                pick(i)
                const box = screen.getBoundingClientRect()
                const there = (/** @type {number} */ mx, /** @type {number} */ my) => ({clientX: box.left + mx / W * box.width, clientY: box.top + (1 - my / H) * box.height, bubbles: true, cancelable: true})
                // The player's: clicked, with "Play".
                if (m.press) return void $(m.press).click()
                if (m.unit) {
                    $('frame').value = m.unit
                    return void $('frame').dispatchEvent(new Event('change'))
                }
                if (m.key) {
                    $('play').checked = true
                    for (const type of ['keydown', 'keyup']) screen.dispatchEvent(new KeyboardEvent(type, {key: m.key}))
                    $('play').checked = false
                    break
                }
                // One of the panel's, by its text; what's typed there.
                if (m.link) return void [...$('info').querySelectorAll('button')].find(b => b.textContent === m.link)?.click()
                if (m.place) {
                    const t = /** @type {HTMLInputElement} */ ($('info').querySelector('.place'))
                    t.value = m.place
                    t.dispatchEvent(new KeyboardEvent('keydown', {key: 'Enter'}))
                    break
                }
                if (m.chat) {
                    const t = /** @type {HTMLInputElement} */ ($('info').querySelector('.typed'))
                    t.value = m.chat
                    t.dispatchEvent(new KeyboardEvent('keydown', {key: 'Enter'}))
                    break
                }
                if (m.play) {
                    const was = $('play').checked
                    $('play').checked = true
                    const [l, b, r, t] = data.nodes[i].rect
                    const on = there((l + r) / 2, (t + b) / 2)
                    for (const type of ['mousemove', 'mousedown', 'mouseup']) screen.dispatchEvent(new MouseEvent(type, {...on, button: m.right ? 2 : 0}))
                    $('play').checked = was
                    break
                }
                if (m.wheel) {
                    const [l, b, r, t] = data.nodes[i].rect
                    for (let k = 0; k < m.wheel; k++) screen.dispatchEvent(new WheelEvent('wheel', {...there((l + r) / 2, (t + b) / 2), deltaY: -100}))
                }
                // Its bar's thumb held, pulled to a place.
                if (m.pull) {
                    const [l, b, r, t] = data.nodes[data.nodes[i].bar.thumb].rect
                    screen.dispatchEvent(new MouseEvent('mousedown', there((l + r) / 2, (t + b) / 2)))
                    screen.dispatchEvent(new MouseEvent('mousemove', there(...m.pull)))
                    screen.dispatchEvent(new MouseEvent('mouseup', there(...m.pull)))
                }
                const r = place()
                if (m.by && r && movable(i)) to(r, r.map((v, k) => v + m.hold[k] * m.by[k % 2]))
                break
            }
        }
    })
    vscode.postMessage({type: 'ready'})
})()
