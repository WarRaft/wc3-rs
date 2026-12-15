'use strict'

/**
 * The storage explorer's page (`storage-explorer.js`): the project's game
 * files as folders of tiles (a folder's, then its files'), each file's
 * picture asked for when its tile comes into view (a texture's made small
 * by the viewer's process; a model drawn here, as the model viewer draws
 * it, on a canvas of its own, one at a time); a search over every name
 * (`*` any letters); a click picks a file, a double click opens it, Copy
 * to project copies it.
 */
;(() => {
    const vscode = acquireVsCodeApi()
    const $ = id => document.getElementById(id)
    const esc = s => String(s).replace(/[&<>"]/g, c => ({'&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;'})[c])
    const state = {names: [], folder: [], search: '', picked: null, thumbs: new Map(), shown: 0, drawn: 0}
    const MODELS = /\.(mdx|mdl)$/i
    const TEXTURES = /\.(blp|dds|tga)$/i

    // A model's picture: drawn on a canvas of its own, then kept as an image.
    const canvas = $('gl')
    const gl = canvas.getContext('webgl2', {preserveDrawingBuffer: true, premultipliedAlpha: false, alpha: true})
    const objects = gl && new EditorObjects.Objects(gl)
    function drawModel(info, body) {
        if (!objects || !info || info.error) return null
        objects.set(EditorProtocol.decode(EditorProtocol.KIND.OBJECTS, body))
        // `placed::INSTANCE` floats.
        const one = new Float32Array(EditorObjects.INSTANCE)
        one.set([1, 1, 1], 4)
        one.set([1, 1, 1], 7)
        one.set([1, 0.012, 0.012], 10)
        objects.setInstances([one])
        const {min, max} = info
        const target = min.map((v, k) => (v + max[k]) / 2)
        const radius = Math.max(Math.hypot(max[0] - min[0], max[1] - min[1], max[2] - min[2]) / 2, 1)
        const d = radius / Math.sin(30 * Math.PI / 180) * 1.05
        const eye = [target[0] + Math.cos(0.3) * Math.cos(0.6) * d, target[1] + Math.cos(0.3) * Math.sin(0.6) * d, target[2] + Math.sin(0.3) * d]
        const {mat4} = EditorCamera
        const mvp = mat4.multiply(mat4.perspective(60 * Math.PI / 180, 1, Math.max(d / 1000, 0.1), d * 20), mat4.lookAt(eye, target, [0, 0, 1]))
        gl.viewport(0, 0, canvas.width, canvas.height)
        gl.clearColor(0, 0, 0, 0)
        gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT)
        const view = target.map((v, i) => v - eye[i])
        const l = Math.hypot(...view)
        const forward = view.map(v => v / l)
        objects.animate = false
        objects.draw(mvp, 0, {right: [forward[1], -forward[0], 0], up: [0, 0, 1], forward, view: forward, eye}, null, 12)
        // Cut to what it draws, in a square, so each fills its tile.
        const w = canvas.width
        const px = new Uint8Array(w * w * 4)
        gl.readPixels(0, 0, w, w, gl.RGBA, gl.UNSIGNED_BYTE, px)
        objects.clear()
        let [x0, y0, x1, y1] = [w, w, -1, -1]
        for (let y = 0; y < w; y++) for (let x = 0; x < w; x++) {
            if (px[(y * w + x) * 4 + 3] > 8) {
                x0 = Math.min(x0, x)
                x1 = Math.max(x1, x)
                y0 = Math.min(y0, y)
                y1 = Math.max(y1, y)
            }
        }
        if (x1 < 0) return null
        const side = Math.max(x1 - x0, y1 - y0) + 3
        const out = document.createElement('canvas')
        out.width = out.height = 96
        const c2 = out.getContext('2d')
        const img = new ImageData(new Uint8ClampedArray(w * w * 4), w, w)
        // Rows top to bottom.
        for (let y = 0; y < w; y++) img.data.set(px.subarray((w - 1 - y) * w * 4, (w - y) * w * 4), y * w * 4)
        const full = document.createElement('canvas')
        full.width = full.height = w
        full.getContext('2d').putImageData(img, 0, 0)
        const top = w - 1 - y1
        const cx = (x0 + x1) / 2 - side / 2
        const cy = top + (y1 - y0) / 2 - side / 2
        c2.drawImage(full, cx, cy, side, side, 0, 0, 96, 96)
        return out.toDataURL('image/png')
    }

    /** The files and folders under the folder shown, or the search's. */
    function entries() {
        if (state.search) {
            const re = new RegExp(state.search.split('*').map(p => p.replace(/[.+?^${}()|[\]\\]/g, '\\$&')).join('.*'), 'i')
            return {folders: [], files: state.names.filter(n => re.test(n)).slice(0, 600)}
        }
        const prefix = state.folder.length ? state.folder.join('\\') + '\\' : ''
        const folders = new Set()
        const files = []
        for (const n of state.names) {
            if (prefix && !n.toLowerCase().startsWith(prefix.toLowerCase())) continue
            const rest = n.slice(prefix.length)
            const i = rest.indexOf('\\')
            if (i >= 0) folders.add(rest.slice(0, i))
            else files.push(n)
        }
        return {folders: [...folders].sort((a, b) => a.localeCompare(b)), files}
    }

    const queue = []
    let busy = false
    function next() {
        if (busy) return
        const name = queue.shift()
        if (!name) return
        busy = true
        vscode.postMessage({type: 'thumb', name, size: 96})
    }
    const observer = new IntersectionObserver(seen => {
        for (const e of seen) {
            if (!e.isIntersecting) continue
            const name = e.target.dataset.file
            observer.unobserve(e.target)
            if (name && !state.thumbs.has(name) && !queue.includes(name)) queue.push(name)
        }
        next()
    })

    function show() {
        const {folders, files} = entries()
        const crumbs = ['<span data-depth="0">(all)</span>', ...state.folder.map((f, i) => `<span data-depth="${i + 1}">${esc(f)}</span>`)]
        $('crumbs').innerHTML = state.search ? `Found ${files.length}${files.length === 600 ? '+' : ''} for “${esc(state.search)}”` : crumbs.join(' \\ ')
        const icon = n => (MODELS.test(n) ? 'fa-cube' : TEXTURES.test(n) ? 'fa-image' : /\.(wav|flac|mp3|ogg)$/i.test(n) ? 'fa-volume-high' : 'fa-file')
        $('tiles').innerHTML =
            folders.map(f => `<div class="tile folder" data-folder="${esc(f)}"><div class="pic"><i class="fa-solid fa-folder"></i></div><div class="name">${esc(f)}</div></div>`).join('') +
            files
                .map(n => {
                    const short = state.search ? n : n.split('\\').pop()
                    const t = state.thumbs.get(n)
                    const pic = t ? `<img src="${t}">` : `<i class="fa-solid ${icon(n)}"></i>`
                    return `<div class="tile file${state.picked === n ? ' picked' : ''}" data-file="${esc(n)}" title="${esc(n)}"><div class="pic">${pic}</div><div class="name">${esc(short)}</div></div>`
                })
                .join('')
        state.shown = folders.length + files.length
        for (const el of $('tiles').querySelectorAll('.tile.file')) {
            const n = el.dataset.file
            if ((MODELS.test(n) || TEXTURES.test(n)) && !state.thumbs.has(n)) observer.observe(el)
        }
        $('copy').disabled = !state.picked
        say()
    }

    function say() {
        vscode.postMessage({type: 'state', names: state.names.length, folder: state.folder.join('\\'), search: state.search, shown: state.shown, thumbs: [...state.thumbs.values()].filter(Boolean).length, drawn: state.drawn, picked: state.picked})
    }

    $('crumbs').addEventListener('click', e => {
        const d = e.target.dataset.depth
        if (d === undefined) return
        state.folder = state.folder.slice(0, Number(d))
        show()
    })
    $('tiles').addEventListener('click', e => {
        const tile = e.target.closest('.tile')
        if (!tile) return
        if (tile.dataset.folder) {
            state.folder.push(tile.dataset.folder)
            show()
        } else {
            state.picked = tile.dataset.file
            for (const el of $('tiles').querySelectorAll('.picked')) el.classList.remove('picked')
            tile.classList.add('picked')
            $('copy').disabled = false
            say()
        }
    })
    $('tiles').addEventListener('dblclick', e => {
        const tile = e.target.closest('.tile.file')
        if (tile) vscode.postMessage({type: 'open', name: tile.dataset.file})
    })
    $('copy').addEventListener('click', () => state.picked && vscode.postMessage({type: 'copy', name: state.picked}))
    let typing = null
    $('search').addEventListener('input', () => {
        clearTimeout(typing)
        typing = setTimeout(() => {
            state.search = $('search').value.trim()
            show()
        }, 200)
    })
    $('graphics').addEventListener('change', () => {
        state.thumbs.clear()
        vscode.postMessage({type: 'graphics', graphics: $('graphics').value})
    })

    window.addEventListener('message', ({data}) => {
        if (data.type === 'names') {
            state.names = data.names
            $('count').textContent = `${data.names.length} files`
            show()
        } else if (data.type === 'thumb') {
            state.thumbs.set(data.name, data.png ? URL.createObjectURL(new Blob([data.png], {type: 'image/png'})) : null)
            busy = false
            show()
            next()
        } else if (data.type === 'model') {
            const url = drawModel(data.info, data.body)
            if (url) state.drawn++
            state.thumbs.set(data.name, url)
            busy = false
            show()
            next()
        } else if (data.type === 'test') {
            if (data.folder !== undefined) state.folder = data.folder ? data.folder.split('\\') : []
            if (data.search !== undefined) {
                state.search = data.search
                $('search').value = data.search
            }
            show()
        }
    })
    vscode.postMessage({type: 'ready'})
})()
