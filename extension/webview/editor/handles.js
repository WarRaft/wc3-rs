/* global EditorLight, EditorObjects */
'use strict'

/**
 * The frame of handles over the things picked (one, or all of several): its box, a handle on each
 * side (pulled, the other side stays), on the corners (its whole size), on
 * top (its height), an arrow over it (raises it) and a ring on the ground (turns it). Drawn as SVG over
 * the view, as big on the screen however far it is.
 *
 * The box is along the map's axes, not the thing's: the game turns a
 * model, then scales it along the map's axes, so that's what a handle can
 * do. It's as tight as the model's vertices are, so what's put edge to
 * edge meets.
 *
 * Lengths are cells, `at` the thing's place, the boxes' points from it.
 */
const EditorHandles = (() => {
    const SVG = 'http://www.w3.org/2000/svg'
    /** How near the mouse takes a handle, the ring (pixels). */
    const REACH = 10
    const RING_REACH = 5
    /** A handle no nearer to the middle than this (pixels): a small or far thing is still taken by itself. */
    const APART = 26
    const NAMES = ['X', 'Y', 'Z']
    /** How far over the top the arrow that raises is (pixels). */
    const OVER = 34
    /** The steps a thing is raised by with Shift (the game's units). */
    const LIFT = 16

    /** The ways a model's reach is measured: all around at five slopes, up, down. */
    const WAYS = [[0, 0, 1], [0, 0, -1]]
    for (const slope of [-60, -30, 0, 30, 60]) {
        for (let i = 0; i < 64; i++) {
            const [a, s] = [i * Math.PI / 32, slope * Math.PI / 180]
            WAYS.push([Math.cos(a) * Math.cos(s), Math.sin(a) * Math.cos(s), Math.sin(s)])
        }
    }

    /** The vertices of `model` that are farthest some way: its box however it's turned; worked out once, its own `min` and `max`'s corners without a mesh. */
    function reachOf(model) {
        if (model.reach) return model.reach
        const found = new Map()
        for (const [x, y, z] of WAYS) {
            let [most, at] = [-Infinity, null]
            for (const p of model.positions ?? []) {
                for (let i = 0; i < p.length; i += 3) {
                    const d = p[i] * x + p[i + 1] * y + p[i + 2] * z
                    if (d > most) [most, at] = [d, [p[i], p[i + 1], p[i + 2]]]
                }
            }
            if (at) found.set(at.join(), at)
        }
        const corners = () => Array.from({length: 8}, (_, i) => [0, 1, 2].map(k => (i >> k & 1 ? model.max : model.min)[k]))
        model.positions = null
        return model.reach = found.size ? [...found.values()] : corners()
    }

    /** The box of a thing drawn: `data` its instance's floats from `o`, `model` an `EditorObjects` one. */
    function boxOf(model, data, o) {
        const shape = reachOf(model).map(p => EditorLight.turned(p, data[o + 3], [data[o + 16], data[o + 17]]).map((v, k) => v * data[o + 4 + k]))
        const lo = [0, 1, 2].map(k => Math.min(...shape.map(p => p[k])))
        const hi = [0, 1, 2].map(k => Math.max(...shape.map(p => p[k])))
        const quarters = data[o + 3] / (Math.PI / 2)
        return {
            at: [data[o], data[o + 1], data[o + 2]], angle: data[o + 3], lo, hi,
            kind: data[o + 13] % 4, straight: Math.abs(quarters - Math.round(quarters)) < 0.01,
            radius: Math.max(0.5, ...shape.map(p => Math.hypot(p[0], p[1]))) + 0.2,
        }
    }

    /** One box round `boxes`, from the point `centre` (x, y) at the foot of the lowest. */
    function boxAround(boxes, centre) {
        const at = [centre[0], centre[1], Math.min(...boxes.map(b => b.at[2]))]
        const lo = [0, 1, 2].map(k => boxes.reduce((v, b) => Math.min(v, b.at[k] + b.lo[k]), Infinity) - at[k])
        const hi = [0, 1, 2].map(k => boxes.reduce((v, b) => Math.max(v, b.at[k] + b.hi[k]), -Infinity) - at[k])
        const radius = boxes.reduce((v, b) => Math.max(v, Math.hypot(b.at[0] - at[0], b.at[1] - at[1]) + b.radius), 0.5)
        return {at, angle: 0, lo, hi, kind: 0, straight: boxes.every(b => b.straight), radius}
    }

    /**
     * The handles of box `b`: `{id, axis (null: all three), side, p}`, `p`
     * where it is from its place. `sizes`: 3 each way apart, 1 all alike, 0 none.
     */
    function handlesOf(b, sizes) {
        const {lo, hi} = b
        const mid = [0, 1, 2].map(k => (lo[k] + hi[k]) / 2)
        const out = []
        if (sizes === 3) {
            for (const axis of [0, 1]) {
                for (const side of [-1, 1]) {
                    // (At its foot: the corners' are at the top, so they're apart however small it is.)
                    const p = [mid[0], mid[1], lo[2]]
                    p[axis] = side < 0 ? lo[axis] : hi[axis]
                    out.push({id: 'xy'[axis] + (side < 0 ? '-' : '+'), axis, side, p})
                }
            }
            // (A flat thing, a carpet, has no height to pull.)
            if (hi[2] - lo[2] > 0.06) out.push({id: 'z+', axis: 2, side: 1, p: [mid[0], mid[1], hi[2]]})
        }
        if (sizes) {
            out.push({id: 'lift', axis: 2, side: 1, p: [mid[0], mid[1], hi[2]]})
            for (const [sx, sy] of [[-1, -1], [1, -1], [1, 1], [-1, 1]]) {
                out.push({id: `corner${sx < 0 ? '-' : '+'}${sy < 0 ? '-' : '+'}`, axis: null, side: [sx, sy], p: [sx < 0 ? lo[0] : hi[0], sy < 0 ? lo[1] : hi[1], hi[2]]})
            }
        }
        return out
    }

    /** What stays where it is while handle `h` of `b` is pulled (from its place): the other side, `both` the middle; `inPlace` its place; its height's always its foot. */
    function anchorOf(b, h, both, inPlace) {
        const of = k => {
            if (inPlace || k === 2) return 0
            if (both) return (b.lo[k] + b.hi[k]) / 2
            const side = h.axis === null ? h.side[k] : h.side
            return side < 0 ? b.hi[k] : b.lo[k]
        }
        return [0, 1, 2].map(k => h.axis === null || h.axis === k ? of(k) : 0)
    }

    /** How far along `axis` from `p` the ray passes nearest it; null: it looks along it. */
    function along(p, axis, {origin, dir}) {
        const w = [0, 1, 2].map(k => p[k] - origin[k])
        const dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
        const [b, c, d, e] = [dir[axis], dot(dir, dir), w[axis], dot(dir, w)]
        const den = c - b * b
        return den < 0.03 * c ? null : (b * e - c * d) / den
    }

    /** `k` times each of `scales` (as drawn), each kept within its `low` and `high`; `{k, stopped: 'low' | 'high' | null}`. */
    function within(k, scales, low, high) {
        const least = Math.max(...scales.map((s, i) => Math.max(low[i], 0.01) / s))
        const most = Math.min(...scales.map((s, i) => high[i] / s))
        if (k >= most) return {k: most, stopped: k > most * 1.001 ? 'high' : null}
        if (k <= least) return {k: least, stopped: k < least * 0.999 ? 'low' : null}
        return {k, stopped: null}
    }

    /**
     * The edge of `others` (`{lo, hi}` on the map) nearest `edge` along
     * `axis`, `reach` off at most: of those beside `box`'s; null: none.
     */
    function snap(edge, axis, box, others, reach) {
        let best = null
        for (const o of others) {
            // What's beside it, or touches it, the other ways.
            if ([0, 1, 2].some(k => k !== axis && (o.lo[k] > box.hi[k] + 0.25 || o.hi[k] < box.lo[k] - 0.25))) continue
            for (const v of [o.lo[axis], o.hi[axis]]) {
                const d = Math.abs(v - edge)
                if (d <= reach && (best === null || d < Math.abs(best - edge))) best = v
            }
        }
        return best
    }

    /**
     * A handle pulled: `start` `{box, handle, scale (its file's), drawn
     * (its file's within the limits), frame (the type's: low, high,
     * onGrid), several, inPlace (each scaled where it stands)}`, `pull` how much bigger the mouse makes it (a corner's: times)
     * or how far it's gone (a side's: cells); `{both, step, others, reach}`.
     * What to send: `by` (the game's units), `scale` the times its file's
     * is; `to` its scale then, `stopped`, `snapped`.
     */
    function pulled(start, pull, {both = false, step = false, others = [], reach = 0} = {}) {
        const {box, handle, scale, drawn, frame, inPlace} = start
        const anchor = anchorOf(box, handle, both || inPlace, frame.onGrid)
        const axes = handle.axis === null ? [0, 1, 2] : [handle.axis]
        const first = axes[0]
        let k = pull
        let snapped = false
        if (handle.axis !== null) {
            const a = handle.axis
            const size = box.hi[a] - box.lo[a]
            // From what stays to the handle (never so short it runs away).
            const arm = handle.side * Math.max(handle.side * (handle.p[a] - anchor[a]), size / 4, 1e-3)
            k = 1 + pull / arm
            if (step) {
                const on = {lo: box.lo.map((v, i) => v + box.at[i]), hi: box.hi.map((v, i) => v + box.at[i])}
                const edge = snap(box.at[a] + handle.p[a] + pull, a, on, others, reach)
                if (edge !== null) {
                    k = 1 + (edge - box.at[a] - handle.p[a]) / arm
                    snapped = k > 0
                }
            }
        }
        // By tenths of its scale.
        if (step && !snapped) k = Math.max(0.1, Math.round(drawn[first] * k * 10) / 10) / drawn[first]
        const held = within(k, axes.map(i => drawn[i]), axes.map(i => frame.low[i]), axes.map(i => frame.high[i]))
        k = held.k
        const times = [0, 1, 2].map(i => axes.includes(i) ? drawn[i] * k / scale[i] : 1)
        return {
            by: anchor.map(f => f === 0 || inPlace ? 0 : f * (1 - k) * 128),
            scale: times, one: times[0],
            to: drawn.map((s, i) => axes.includes(i) ? s * k : s),
            size: [0, 1, 2].map(i => (box.hi[i] - box.lo[i]) * (axes.includes(i) ? k : 1) * 128),
            stopped: held.stopped, snapped: snapped && !held.stopped,
        }
    }

    /**
     * The arrow pulled by `gone` cells: what to send, as `pulled`'s. With
     * `step` its foot to the top or foot of what's beside it, else by `LIFT`.
     */
    function lifted(start, gone, {step = false, others = [], reach = 0} = {}) {
        const {box} = start
        let snapped = false
        if (step) {
            const foot = box.at[2] + box.lo[2]
            const on = {lo: box.lo.map((v, i) => v + box.at[i]), hi: box.hi.map((v, i) => v + box.at[i])}
            // (Those beside it on the map, whatever their height.)
            const edge = snap(foot + gone, 2, on, others, reach)
            snapped = edge !== null
            gone = snapped ? edge - foot : Math.round(gone * 128 / LIFT) * LIFT / 128
        }
        return {by: [0, 0, gone * 128], scale: [1, 1, 1], one: 1, lift: gone * 128, z: (box.at[2] + gone) * 128, snapped}
    }

    const round = v => String(Math.round(v * 100) / 100)

    /** What's said beside the mouse of `r` (`pulled`'s). */
    function said(start, r) {
        if (r.lift !== undefined) {
            const by = `${r.lift < 0 ? '−' : '+'}${Math.abs(Math.round(r.lift))}`
            return [start.several ? `Z ${by}` : `Z ${Math.round(r.z)} (${by})`, r.snapped ? 'to its neighbour\'s edge' : '']
        }
        const {handle, box, frame, several, inPlace} = start
        const one = handle.axis === null
        const first = handle.axis ?? 0
        const uneven = Math.abs(r.to[0] - r.to[1]) > 1e-3 * r.to[0]
        const what = several ? `${one ? '' : `${NAMES[first]} `}× ${round(r.to[first])}${one || inPlace ? '' : ` · ${Math.round(r.size[first])}`}` : one ? `× ${r.to.every(v => Math.abs(v - r.to[0]) < 1e-3) ? round(r.to[0]) : r.to.map(round).join(', ')}` : `${NAMES[handle.axis]} ${round(r.to[handle.axis])} · ${Math.round(r.size[handle.axis])}`
        const why = r.stopped && several ? `One of them is at the ${r.stopped === 'high' ? 'most its type allows (Maximum' : 'least its type allows (Minimum'} Scale)`
            : r.stopped === 'high' ? `${round(frame.high[first])} is the most its type allows (Maximum Scale)`
            : r.stopped === 'low' && frame.low[first] > 0.01 ? `${round(frame.low[first])} is the least its type allows (Minimum Scale)`
                : r.snapped ? 'to its neighbour\'s edge'
                    : !one && handle.axis < 2 && !box.straight && uneven ? 'The game scales along the map\'s axes: skewed, unless it\'s turned by quarters' : ''
        return [what, why]
    }

    /** What a handle (`Handles.at`'s) does, for the mouse over it. */
    function about(what) {
        if (!what) return ['']
        if (what === 'ring') return ['Turn', 'Shift: by 15°']
        const {id, axis} = what.handle
        if (id === 'lift') return ['Height (Z)', `Raise or lower. Shift: by ${LIFT}, to its neighbours' edges`]
        return [axis === null ? 'Scale' : `Scale ${NAMES[axis]}`, `${axis === 2 ? '' : 'Alt: from the middle. '}Shift: by steps${axis === null ? '' : ', to its neighbours\' edges'}`]
    }

    class Handles {
        /** @param {HTMLElement} view the map's canvas: drawn right over it, under every window beside it; `project` a point's place on the screen (pixels of the view, null behind it) */
        constructor(view, project) {
            this.project = project
            const make = (tag, className, into) => {
                const e = document.createElementNS(SVG, tag)
                e.setAttribute('class', className)
                into?.append(e)
                return e
            }
            this.svg = make('svg', 'handles')
            this.svg.setAttribute('hidden', '')
            this.ring = make('path', 'handle-ring', this.svg)
            this.lines = make('path', 'handle-box', this.svg)
            this.stem = make('path', 'handle-stem', this.svg)
            this.knob = make('circle', 'handle-knob', this.svg)
            this.knob.setAttribute('r', 5)
            this.marks = new Map()
            for (const id of ['x-', 'x+', 'y-', 'y+', 'z+', 'corner--', 'corner+-', 'corner++', 'corner-+']) {
                const m = make('rect', `handle ${id.startsWith('corner') ? 'corner' : id[0]}`, this.svg)
                for (const [k, v] of Object.entries({width: 10, height: 10, x: -5, y: -5, rx: id.startsWith('corner') ? 1 : 5})) m.setAttribute(k, v)
                this.marks.set(id, m)
            }
            const lift = make('path', 'handle z lift', this.svg)
            lift.setAttribute('d', 'M0 -11L7 -3H2.5V3H7L0 11L-7 3H-2.5V-3H-7Z')
            this.marks.set('lift', lift)
            this.label = document.createElement('div')
            this.label.className = 'handle-label'
            this.label.hidden = true
            view.after(this.svg, this.label)
            this.box = null
            this.hot = ''
            this.drawn = ''
            /** Where each is on the screen: `{handle, at}`; the ring's points. */
            this.places = []
            this.ringAt = []
        }

        hide() {
            if (!this.box) return
            this.box = null
            this.places = []
            this.ringAt = []
            this.drawn = ''
            this.svg.setAttribute('hidden', '')
        }

        /** The frame of `box` (`boxOf`'s) as it's seen now; `sizes` as `handlesOf`'s, `turns`: with the ring; `direction` the view's. */
        show(box, sizes, turns, direction) {
            this.box = box
            const to = p => this.project([0, 1, 2].map(k => box.at[k] + p[k]))
            const path = (points, closed) => points.some(p => !p) ? '' : `M${points.map(p => p.map(v => v.toFixed(1)).join(' ')).join('L')}${closed ? 'Z' : ''}`
            const {lo, hi} = box
            // The box's corners (bit k: the far side of axis k), its twelve edges.
            const at = Array.from({length: 8}, (_, i) => to([0, 1, 2].map(k => (i >> k & 1 ? hi : lo)[k])))
            const edges = [[0, 1, 3, 2], [4, 5, 7, 6]].map(f => path(f.map(i => at[i]), true)).join('') + [0, 1, 2, 3].map(i => path([at[i], at[i + 4]])).join('')
            const centre = to([0, 1, 2].map(k => (lo[k] + hi[k]) / 2))
            this.places = []
            if (centre) {
                for (const handle of handlesOf(box, sizes)) {
                    // Seen along its axis it can't be pulled.
                    if (handle.axis !== null && Math.abs(direction[handle.axis]) > 0.985) continue
                    const at = to(handle.p)
                    if (!at) continue
                    if (handle.id === 'lift') {
                        // Over the top's handle, as far however big it is.
                        const up = to([handle.p[0], handle.p[1], handle.p[2] + 0.25])
                        const long = up && Math.hypot(up[0] - at[0], up[1] - at[1])
                        if (!long) continue
                        const way = up.map((v, k) => (v - at[k]) / long)
                        // (The top's pushed off the middle: from there.)
                        const off = Math.max(0, APART - Math.hypot(at[0] - centre[0], at[1] - centre[1])) + OVER
                        this.places.push({handle, at: at.map((v, k) => v + way[k] * off), from: at})
                        continue
                    }
                    const [dx, dy] = [at[0] - centre[0], at[1] - centre[1]]
                    const far = Math.hypot(dx, dy)
                    if (far < APART && far > 0.5) this.places.push({handle, at: [centre[0] + dx / far * APART, centre[1] + dy / far * APART]})
                    else this.places.push({handle, at})
                }
            }
            const round = a => to([Math.cos(a) * box.radius, Math.sin(a) * box.radius, 0])
            const ring = turns ? Array.from({length: 64}, (_, i) => round(i / 32 * Math.PI)) : []
            this.ringAt = ring.some(p => !p) ? [] : ring
            const knob = turns ? round(box.angle) : null
            const parts = {
                lines: sizes ? edges : '',
                ring: path(this.ringAt, true), knob: knob ? `translate(${knob.map(v => v.toFixed(1)).join(' ')})` : '',
            }
            const lift = this.places.find(p => p.from)
            parts.stem = lift ? path([lift.from, lift.at]) : ''
            const now = JSON.stringify([parts, this.hot, this.places.map(p => [p.handle.id, ...p.at.map(v => Math.round(v * 10))])])
            if (now === this.drawn) return
            this.drawn = now
            this.svg.removeAttribute('hidden')
            this.lines.setAttribute('d', parts.lines)
            this.stem.setAttribute('d', parts.stem)
            this.ring.setAttribute('d', this.ringAt.length ? parts.ring : '')
            this.ring.classList.toggle('hot', this.hot === 'ring')
            this.knob.setAttribute('transform', parts.knob || 'translate(-99 -99)')
            this.knob.classList.toggle('hot', this.hot === 'ring')
            const places = new Map(this.places.map(p => [p.handle.id, p.at]))
            for (const [id, mark] of this.marks) {
                const at = places.get(id)
                mark.setAttribute('transform', at ? `translate(${at.map(v => v.toFixed(1)).join(' ')})` : 'translate(-99 -99)')
                mark.classList.toggle('hot', this.hot === id)
            }
        }

        /** Whether `(x, y)` of the view is over `box` as it's seen. */
        covers(box, x, y) {
            const at = Array.from({length: 8}, (_, i) => this.project([0, 1, 2].map(k => box.at[k] + (i >> k & 1 ? box.hi : box.lo)[k])))
            if (at.some(p => !p)) return false
            return [x, y].every((v, k) => v >= Math.min(...at.map(p => p[k])) - 2 && v <= Math.max(...at.map(p => p[k])) + 2)
        }

        /** What's at `(x, y)` of the view: a handle's place, `'ring'`, null. */
        at(x, y) {
            if (!this.box) return null
            let best = null
            let near = REACH
            for (const p of this.places) {
                const d = Math.hypot(p.at[0] - x, p.at[1] - y)
                if (d <= near) [best, near] = [p, d]
            }
            if (best) return best
            return this.ringAt.some((a, i) => {
                const b = this.ringAt[(i + 1) % this.ringAt.length]
                const [ux, uy] = [b[0] - a[0], b[1] - a[1]]
                const t = Math.max(0, Math.min(1, ((x - a[0]) * ux + (y - a[1]) * uy) / (ux * ux + uy * uy || 1)))
                return Math.hypot(a[0] + ux * t - x, a[1] + uy * t - y) <= RING_REACH
            }) ? 'ring' : null
        }

        /** The mouse's look over `what` (`at`'s), and it lit. */
        cursor(what) {
            this.hot = what === 'ring' ? 'ring' : what?.handle.id ?? ''
            if (!what) return ''
            if (what === 'ring') return 'grab'
            const c = this.project([0, 1, 2].map(k => this.box.at[k] + (this.box.lo[k] + this.box.hi[k]) / 2)) ?? what.at
            const turn = Math.round(Math.atan2(what.at[1] - c[1], what.at[0] - c[0]) / (Math.PI / 4))
            return ['ew-resize', 'nwse-resize', 'ns-resize', 'nesw-resize'][(turn + 8) % 4]
        }

        /** Words beside the mouse (`x`, `y` of the view); none: hidden. */
        say(x, y, what, why = '') {
            this.label.hidden = !what
            if (!what) return
            const main = document.createElement('b')
            main.textContent = what
            this.label.replaceChildren(main)
            if (why) {
                const more = document.createElement('span')
                more.textContent = why
                this.label.append(more)
            }
            const stage = this.label.parentElement
            this.label.style.left = `${Math.max(4, Math.min(x + 18, stage.clientWidth - this.label.offsetWidth - 4))}px`
            this.label.style.top = `${Math.max(4, Math.min(y + 18, stage.clientHeight - this.label.offsetHeight - 4))}px`
        }
    }

    /** The boxes of the doodads and destructables near `box` but those picked (`file:index` keys), on the map: what a side is snapped to. */
    function neighbours(objects, box, picked, far = 24) {
        const out = []
        ;(objects.instanceData ?? []).forEach((data, i) => {
            const model = objects.models[i]
            for (let o = 0; model?.min && o < data.length; o += EditorObjects.INSTANCE) {
                // (Kinds from 4 on are click helpers.)
                if (data[o + 13] >= 2 || picked.has(`0:${data[o + 14]}`) || [0, 1].some(k => data[o + k] < box.at[k] + box.lo[k] - far || data[o + k] > box.at[k] + box.hi[k] + far)) continue
                const b = boxOf(model, data, o)
                out.push({lo: b.lo.map((v, k) => v + b.at[k]), hi: b.hi.map((v, k) => v + b.at[k])})
            }
        })
        return out
    }

    return {Handles, boxOf, boxAround, handlesOf, anchorOf, along, pulled, lifted, said, about, neighbours, LIFT}
})()
