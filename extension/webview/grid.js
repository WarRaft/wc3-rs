// @ts-check
'use strict'

/**
 * Grid Cut's arithmetic, the same in the image viewer's page and in the
 * extension (Grid Cut in the Explorer): a sheet of pictures cut into
 * cells, on each side an offset and a cell's size.
 *
 * A picture is `{width, height, rgba}`, its rows top to bottom; a grid
 * `{ox, cw, oy, ch}`: the first column's left, a cell's width, the first
 * row's top, a cell's height.
 */
;(root => {
    /** Is the pixel at `i` (an RGBA offset) like the background `bg`: clear when it is, else its colour? */
    const alike = (/** @type {Uint8Array} */ p, /** @type {number} */ i, /** @type {ArrayLike<number>} */ bg) =>
        bg[3] === 0 ? p[i + 3] < 16 : Math.abs(p[i] - bg[0]) + Math.abs(p[i + 1] - bg[1]) + Math.abs(p[i + 2] - bg[2]) + Math.abs(p[i + 3] - bg[3]) <= 24

    /**
     * A grid guessed (no network finds one): the background the corner's;
     * the lines all background split the sheet into runs of something; a
     * cell their pitch, first to last (a sheet's is often not a whole
     * number: 1024 for 5 is 204.8), smaller when as many cells don't fit;
     * the offset centring what's in a cell.
     */
    function guess(/** @type {{width: number, height: number, rgba: Uint8Array}} */ p) {
        const bg = p.rgba.slice(0, 4)
        const empty = (/** @type {boolean} */ cols, /** @type {number} */ n) => {
            const across = cols ? p.height : p.width
            for (let k = 0; k < across; k++) {
                const [x, y] = cols ? [n, k] : [k, n]
                if (!alike(p.rgba, (y * p.width + x) * 4, bg)) return false
            }
            return true
        }
        const axis = (/** @type {boolean} */ cols) => {
            const size = cols ? p.width : p.height
            /** @type {{start: number, end: number}[]} */
            const runs = []
            for (let n = 0; n < size; n++) {
                if (empty(cols, n)) continue
                const last = runs[runs.length - 1]
                if (last && last.end === n) last.end = n + 1
                else runs.push({start: n, end: n + 1})
            }
            if (runs.length < 2) return {offset: 0, cell: size}
            const most = (/** @type {number[]} */ list) => {
                const count = new Map()
                for (const v of list) count.set(v, (count.get(v) ?? 0) + 1)
                return [...count.entries()].sort((a, b) => b[1] - a[1] || b[0] - a[0])[0][0]
            }
            let cell = Math.max(1, Math.floor((runs[runs.length - 1].start - runs[0].start) / (runs.length - 1)))
            const length = Math.min(cell, most(runs.map(r => r.end - r.start)))
            let offset = Math.max(0, runs[0].start - Math.floor((cell - length) / 2))
            if (runs.length * cell > size) cell = Math.max(1, Math.floor(size / runs.length))
            if (offset + runs.length * cell > size) offset = size - runs.length * cell
            return {offset: Math.min(offset, size - 1), cell: Math.max(1, Math.min(cell, size))}
        }
        const x = axis(true)
        const y = axis(false)
        return {ox: x.offset, cw: x.cell, oy: y.offset, ch: y.cell}
    }

    /** The whole cells: each one's row, column, place, and whether it's empty (all the corner's colour, or clear). */
    function cells(/** @type {{width: number, height: number, rgba: Uint8Array}} */ p, /** @type {{ox: number, cw: number, oy: number, ch: number}} */ g) {
        const bg = p.rgba.slice(0, 4)
        const out = []
        for (let row = 0, y = g.oy; y + g.ch <= p.height; row++, y += g.ch) {
            for (let col = 0, x = g.ox; x + g.cw <= p.width; col++, x += g.cw) {
                let empty = true
                for (let yy = y; yy < y + g.ch && empty; yy++) for (let xx = x; xx < x + g.cw; xx++) {
                    if (!alike(p.rgba, (yy * p.width + xx) * 4, bg)) {
                        empty = false
                        break
                    }
                }
                out.push({row, col, x, y, empty})
            }
        }
        return out
    }

    /** A cell's pixels. */
    function pixels(/** @type {{width: number, height: number, rgba: Uint8Array}} */ p, /** @type {number} */ x, /** @type {number} */ y, /** @type {number} */ w, /** @type {number} */ h) {
        const out = new Uint8Array(w * h * 4)
        for (let yy = 0; yy < h; yy++) out.set(p.rgba.subarray(((y + yy) * p.width + x) * 4, ((y + yy) * p.width + x + w) * 4), yy * w * 4)
        return out
    }

    /** A cell's name: `<stem>_<row>_<column>`, padded to the most there are. */
    function name(/** @type {string} */ stem, /** @type {number} */ row, /** @type {number} */ col, /** @type {number} */ rows, /** @type {number} */ cols) {
        return `${stem}_${String(row + 1).padStart(String(rows).length, '0')}_${String(col + 1).padStart(String(cols).length, '0')}`
    }

    const api = {alike, guess, cells, pixels, name}
    if (typeof module !== 'undefined' && module.exports) module.exports = api
    else root.Grid = api
})(typeof window !== 'undefined' ? window : globalThis)
