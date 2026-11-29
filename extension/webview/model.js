'use strict'

/**
 * The model viewer's page (`model-viewer.js`): a model drawn as the World
 * Editor draws what a map places (`editor/objects.js`, `particles.js`:
 * its geosets' layers as the game blends them, its bones moving it, its
 * particles), one of it where the model is, turned about by the mouse.
 * The extension sends it what the viewer's process (`wc3 model`) made of
 * the text as it is now; the page asks for another animation, says what
 * it shows (for the tests), and opens the text.
 *
 * The mouse: a left drag turns about the model, a right (or middle, or
 * Shift+left) drag moves along the picture, the wheel brings it nearer;
 * a double click looks at all of it again.
 */
;(() => {
    const vscode = acquireVsCodeApi()
    const canvas = document.getElementById('view')
    const gl = canvas.getContext('webgl2', {antialias: true, premultipliedAlpha: false})
    const objects = gl && new EditorObjects.Objects(gl)
    const {mat4} = EditorCamera
    const $ = id => document.getElementById(id)

    /** The players' colours, as the game has them. */
    const TEAMS = [
        ['Red', [255, 3, 3]], ['Blue', [0, 66, 255]], ['Teal', [28, 230, 185]], ['Purple', [84, 0, 129]],
        ['Yellow', [255, 252, 1]], ['Orange', [254, 186, 14]], ['Green', [32, 192, 0]], ['Pink', [229, 91, 176]],
        ['Gray', [149, 150, 151]], ['Light blue', [126, 191, 241]], ['Dark green', [16, 98, 70]], ['Brown', [78, 42, 4]],
    ]
    const state = {info: null, playing: true, team: 0, yaw: 0.5, pitch: 0.3, distance: 300, target: [0, 0, 0], start: performance.now(), paused: 0, framed: false, drawn: 0}

    for (const [i, [name]] of TEAMS.entries()) $('team').add(new Option(name, String(i)))
    $('team').addEventListener('change', () => {
        state.team = Number($('team').value)
        place()
    })
    $('sequence').addEventListener('change', () => vscode.postMessage({type: 'sequence', index: Number($('sequence').value)}))
    $('play').addEventListener('click', () => {
        state.playing = !state.playing
        if (state.playing) state.start = performance.now() - state.paused
        else state.paused = performance.now() - state.start
        $('play').innerHTML = state.playing ? '<i class="fa-solid fa-pause"></i>' : '<i class="fa-solid fa-play"></i>'
        say()
    })
    $('text').addEventListener('click', () => vscode.postMessage({type: 'openText'}))
    $('frame').addEventListener('click', frame)

    /** The one model where it is, in the player's colour. */
    function place() {
        if (!objects?.models.length) return
        const one = new Float32Array(16)
        one.set([1, 1, 1], 4)
        one.set([1, 1, 1], 7)
        one.set(TEAMS[state.team][1].map(v => v / 255), 10)
        objects.setInstances([one])
    }

    /** All of it in view. */
    function frame() {
        const {min, max} = state.info ?? {min: [-50, -50, -50], max: [50, 50, 50]}
        state.target = min.map((v, k) => (v + max[k]) / 2)
        const radius = Math.max(Math.hypot(max[0] - min[0], max[1] - min[1], max[2] - min[2]) / 2, 1)
        state.distance = radius / Math.sin(30 * Math.PI / 180) * 1.1
    }

    function eye() {
        const {yaw, pitch, distance, target} = state
        return [target[0] + Math.cos(pitch) * Math.cos(yaw) * distance, target[1] + Math.cos(pitch) * Math.sin(yaw) * distance, target[2] + Math.sin(pitch) * distance]
    }

    // The mouse.
    let drag = null
    canvas.addEventListener('contextmenu', e => e.preventDefault())
    canvas.addEventListener('pointerdown', e => {
        drag = {x: e.clientX, y: e.clientY, pan: e.button !== 0 || e.shiftKey}
        canvas.setPointerCapture(e.pointerId)
    })
    canvas.addEventListener('pointerup', () => (drag = null))
    canvas.addEventListener('pointermove', e => {
        if (!drag) return
        const dx = e.clientX - drag.x
        const dy = e.clientY - drag.y
        drag.x = e.clientX
        drag.y = e.clientY
        if (drag.pan) {
            const {right, up} = basis()
            const k = state.distance / canvas.clientHeight
            state.target = state.target.map((v, i) => v - right[i] * dx * k + up[i] * dy * k)
        } else {
            state.yaw -= dx * 0.01
            state.pitch = Math.max(-1.5, Math.min(1.5, state.pitch + dy * 0.01))
        }
    })
    canvas.addEventListener('wheel', e => {
        e.preventDefault()
        state.distance = Math.max(1, state.distance * Math.exp(e.deltaY * 0.001))
    }, {passive: false})
    canvas.addEventListener('dblclick', frame)

    function basis() {
        const e = eye()
        const view = state.target.map((v, i) => v - e[i])
        const l = Math.hypot(...view) || 1
        const forward = view.map(v => v / l)
        const r = [forward[1], -forward[0], 0]
        const rl = Math.hypot(...r) || 1
        const right = r.map(v => v / rl)
        const up = [right[1] * forward[2] - right[2] * forward[1], right[2] * forward[0] - right[0] * forward[2], right[0] * forward[1] - right[1] * forward[0]]
        return {forward, right, up, eye: e}
    }

    function draw(now) {
        requestAnimationFrame(draw)
        const dpr = window.devicePixelRatio || 1
        const w = Math.max(1, Math.round(canvas.clientWidth * dpr))
        const h = Math.max(1, Math.round(canvas.clientHeight * dpr))
        if (canvas.width !== w || canvas.height !== h) {
            canvas.width = w
            canvas.height = h
        }
        if (!gl) return
        gl.viewport(0, 0, w, h)
        const bg = getComputedStyle(document.body).getPropertyValue('--view-background').trim().split(',').map(Number)
        gl.clearColor(bg[0] ?? 0.1, bg[1] ?? 0.1, bg[2] ?? 0.1, 1)
        gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT)
        if (!objects?.models.length) return
        const {forward, right, up, eye: e} = basis()
        const near = Math.max(state.distance / 1000, 0.1)
        const projection = mat4.perspective(60 * Math.PI / 180, w / h, near, state.distance * 20 + 1000)
        const mvp = mat4.multiply(projection, mat4.lookAt(e, state.target, [0, 0, 1]))
        const time = (state.playing ? now - state.start : state.paused) / 1000
        objects.animate = true
        objects.draw(mvp, time, {right, up, forward, view: forward, eye: e}, null, 12)
        state.drawn++
    }
    requestAnimationFrame(draw)

    /** What's shown, for the tests. */
    function say() {
        const i = state.info
        vscode.postMessage({type: 'rendered', error: i?.error ?? '', name: i?.name ?? '', sequence: i?.sequence ?? -1, sequences: (i?.sequences ?? []).map(s => s.name), geosets: objects?.models[0]?.geosets.length ?? 0, textures: (objects?.textures ?? []).length, missing: (i?.textures ?? []).filter(t => t.error).map(t => t.path), playing: state.playing, team: state.team, webgl: !!gl})
    }

    const esc = s => String(s).replace(/[&<>"]/g, c => ({'&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;'})[c])

    window.addEventListener('message', ({data}) => {
        // For the tests: the camera turned as a drag would.
        if (data.type === 'turn') {
            state.yaw = data.yaw ?? state.yaw
            state.pitch = data.pitch ?? state.pitch
            return
        }
        if (data.type !== 'view') return
        const info = data.info
        state.info = info
        $('error').textContent = info.error || ''
        $('error').hidden = !info.error
        if (info.error && !info.sequences) {
            // Not a model now (its text half-written): the last one stays.
            say()
            return
        }
        const select = $('sequence')
        select.innerHTML = info.sequences.map((s, i) => `<option value="${i}">${esc(s.name)} (${s.start}–${s.end}${s.looping ? '' : ', once'})</option>`).join('') || '<option value="-1">(no animations)</option>'
        select.value = String(info.sequence)
        const missing = info.textures.filter(t => t.error)
        $('about').textContent = `${info.name || ''} · v${info.version} · ${info.geosets} geosets, ${info.vertices} vertices, ${info.triangles} triangles, ${info.nodes} bones and helpers, ${info.textures.length} textures${missing.length ? ` (${missing.length} not found)` : ''}`
        $('about').title = missing.map(t => t.error).join('\n')
        if (objects) {
            objects.set(EditorProtocol.decode(EditorProtocol.KIND.OBJECTS, data.body))
            place()
        }
        if (!state.framed) {
            frame()
            state.framed = true
        }
        state.start = performance.now()
        say()
    })
    if (!gl) $('error').textContent = 'WebGL 2 is off here: the model can\'t be drawn.'
    vscode.postMessage({type: 'ready'})
})()
