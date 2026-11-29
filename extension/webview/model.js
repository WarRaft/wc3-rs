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
 * Editing (the Edit button), as Retera's Model Studio: the model as its
 * file has it (no animation, every geoset), its vertices shown as
 * points and its bones and helpers as points with lines to their
 * parents. Q picks vertices (a box dragged; Shift adds, Alt takes off;
 * a click the nearest), W moves them in the picture's plane, E turns
 * them about the view's axis, R scales them, each about the picked ones'
 * middle; Delete deletes them with their triangles; the panel splits
 * them off, puts team colour under them, makes their normals again or
 * turns them round, gives them to a bone. Each is an operation of
 * `mdx-rs`'s (`edit`), done by the viewer's process on the text: the
 * text changes (the page draws it again from there), and VS Code's undo
 * takes it back.
 *
 * The mouse: a left drag turns about the model (editing: the tool's; a
 * right drag turns), a right (or middle, or Shift+left) drag moves along
 * the picture (editing: middle, Shift+right), the wheel brings it nearer;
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
    /** `viewer::BIND_POSE`: the model as its file has it. */
    const BIND_POSE = -2
    const state = {
        info: null, playing: true, team: 0, yaw: 0.5, pitch: 0.3, distance: 300, target: [0, 0, 0], start: performance.now(), paused: 0, framed: false, drawn: 0,
        // Editing: on, the tool, the vertices picked (geoset index → set of
        // vertex indices), each geoset's vertices (its index → positions),
        // the animation shown before, what the last edit said.
        editing: false, tool: 'select', picked: new Map(), mesh: new Map(), before: -1, said: '', busy: false,
        // A drag of the tool's: where it began, how far it's gone (pixels).
        drag: null,
    }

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
    $('edit').addEventListener('click', () => setEditing(!state.editing))
    for (const tool of ['select', 'move', 'rotate', 'scale']) $(`tool-${tool}`).addEventListener('click', () => setTool(tool))
    $('do-delete').addEventListener('click', () => run('delete'))
    $('do-split').addEventListener('click', () => run('split'))
    $('do-team').addEventListener('click', () => run('team'))
    $('do-normals').addEventListener('click', () => run('normals'))
    $('do-flip').addEventListener('click', () => run('flip'))
    $('do-rig').addEventListener('click', () => run('rig'))
    $('do-all').addEventListener('click', () => pickAll())
    $('do-none').addEventListener('click', () => pickNone())

    function setEditing(on) {
        state.editing = on
        document.body.classList.toggle('editing', on)
        $('edit').classList.toggle('on', on)
        $('sequence').disabled = on
        if (on) state.before = state.info?.sequence ?? -1
        vscode.postMessage({type: 'sequence', index: on ? BIND_POSE : state.before})
        if (!on) state.picked.clear()
        showPicked()
    }

    function setTool(tool) {
        state.tool = tool
        for (const t of ['select', 'move', 'rotate', 'scale']) $(`tool-${t}`).classList.toggle('on', t === tool)
    }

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

    /** The picture's matrix now. */
    function matrix() {
        const {eye: e} = basis()
        const near = Math.max(state.distance / 1000, 0.1)
        const projection = mat4.perspective(60 * Math.PI / 180, canvas.clientWidth / Math.max(canvas.clientHeight, 1), near, state.distance * 20 + 1000)
        return mat4.multiply(projection, mat4.lookAt(e, state.target, [0, 0, 1]))
    }

    /** Where a point is in the page (CSS pixels), or null behind the eye. */
    function project(mvp, x, y, z) {
        const w = mvp[3] * x + mvp[7] * y + mvp[11] * z + mvp[15]
        if (w <= 0) return null
        const cx = (mvp[0] * x + mvp[4] * y + mvp[8] * z + mvp[12]) / w
        const cy = (mvp[1] * x + mvp[5] * y + mvp[9] * z + mvp[13]) / w
        return [(cx + 1) / 2 * canvas.clientWidth, (1 - cy) / 2 * canvas.clientHeight]
    }

    // Picking.
    function pickBox(x0, y0, x1, y1, how) {
        const mvp = matrix()
        const [ax, bx, ay, by] = [Math.min(x0, x1), Math.max(x0, x1), Math.min(y0, y1), Math.max(y0, y1)]
        const click = bx - ax < 4 && by - ay < 4
        if (how === 'set') state.picked.clear()
        let nearest = null
        for (const [g, pos] of state.mesh) {
            for (let i = 0; i < pos.length / 3; i++) {
                const p = project(mvp, pos[i * 3], pos[i * 3 + 1], pos[i * 3 + 2])
                if (!p) continue
                if (click) {
                    const d = Math.hypot(p[0] - x0, p[1] - y0)
                    if (d < 8 && (!nearest || d < nearest.d)) nearest = {g, i, d}
                } else if (p[0] >= ax && p[0] <= bx && p[1] >= ay && p[1] <= by) mark(g, i, how)
            }
        }
        if (nearest) mark(nearest.g, nearest.i, how)
        showPicked()
    }

    function mark(g, i, how) {
        if (!state.picked.has(g)) state.picked.set(g, new Set())
        if (how === 'remove') state.picked.get(g).delete(i)
        else state.picked.get(g).add(i)
    }

    function pickAll() {
        for (const [g, pos] of state.mesh) state.picked.set(g, new Set(Array.from({length: pos.length / 3}, (_, i) => i)))
        showPicked()
    }

    function pickNone() {
        state.picked.clear()
        showPicked()
    }

    function pickedCount() {
        let n = 0
        for (const s of state.picked.values()) n += s.size
        return n
    }

    function showPicked() {
        for (const [g, s] of [...state.picked]) if (!s.size || !state.mesh.has(g)) state.picked.delete(g)
        const n = pickedCount()
        $('picked').textContent = n ? `${n} vertices picked in ${state.picked.size} geoset${state.picked.size > 1 ? 's' : ''}` : 'Nothing picked: Q and drag a box'
        for (const id of ['do-delete', 'do-split', 'do-team', 'do-normals', 'do-flip', 'do-rig']) $(id).disabled = !n || state.busy
        points.dirty = true
        say()
    }

    /** The middle of the picked vertices' box. */
    function middle() {
        const min = [Infinity, Infinity, Infinity]
        const max = [-Infinity, -Infinity, -Infinity]
        for (const [g, s] of state.picked) {
            const pos = state.mesh.get(g)
            for (const i of s) for (let k = 0; k < 3; k++) {
                min[k] = Math.min(min[k], pos[i * 3 + k])
                max[k] = Math.max(max[k], pos[i * 3 + k])
            }
        }
        return min.map((v, k) => (v + max[k]) / 2)
    }

    /** Each geoset's picked vertices, in order. */
    function byGeoset() {
        return [...state.picked].map(([g, s]) => [g, [...s].sort((a, b) => a - b)])
    }

    /** The operations for `what`, sent; the picks kept when the vertices stay. */
    function run(what, extra = {}) {
        if (!pickedCount() || state.busy) return
        const ops = []
        const groups = byGeoset()
        if (what === 'transform') {
            const about = middle()
            for (const [g, vertices] of groups) ops.push({op: 'transform_vertices', geoset: g, vertices, about, ...extra})
        } else if (what === 'delete') {
            for (const [g, vertices] of groups) ops.push({op: 'delete_vertices', geoset: g, vertices})
        } else if (what === 'split') {
            // Each after the others: the later geosets' indices don't move.
            for (const [g, vertices] of groups.reverse()) ops.push({op: 'split_geoset', geoset: g, vertices})
        } else if (what === 'team') {
            for (const [g, vertices] of groups.reverse()) ops.push({op: 'add_team_color', geoset: g, vertices: vertices.length === state.mesh.get(g).length / 3 ? null : vertices})
        } else if (what === 'normals') {
            for (const [g] of groups) ops.push({op: 'recalculate_normals', geoset: g})
        } else if (what === 'flip') {
            for (const [g] of groups) ops.push({op: 'flip_normals', geoset: g, faces: true})
        } else if (what === 'rig') {
            const bone = $('rig-bone').value
            if (!bone) return
            for (const [g, vertices] of groups) ops.push({op: 'rig', geoset: g, vertices, bones: [bone]})
        }
        if (!ops.length) return
        state.busy = true
        // The vertices go or move to other geosets: the picks with them.
        state.keep = what === 'transform' || what === 'normals' || what === 'flip' || what === 'rig'
        vscode.postMessage({type: 'edit', ops})
        showPicked()
    }

    // The mouse.
    let drag = null
    const box = $('box')
    canvas.addEventListener('contextmenu', e => e.preventDefault())
    canvas.addEventListener('pointerdown', e => {
        const toolDrag = state.editing && e.button === 0 && !e.shiftKey
        drag = {x: e.clientX, y: e.clientY, x0: e.offsetX, y0: e.offsetY, tool: toolDrag ? state.tool : null, pan: state.editing ? e.button === 1 || (e.button === 2 && e.shiftKey) : e.button !== 0 || e.shiftKey, how: e.altKey ? 'remove' : e.shiftKey ? 'add' : 'set'}
        if (drag.tool === 'select' && e.shiftKey) drag.how = 'add'
        if (drag.tool && drag.tool !== 'select') {
            if (!pickedCount()) drag.tool = null
            else state.drag = {tool: drag.tool, dx: 0, dy: 0}
        }
        canvas.setPointerCapture(e.pointerId)
    })
    canvas.addEventListener('pointerup', e => {
        if (drag?.tool === 'select') {
            box.hidden = true
            pickBox(drag.x0, drag.y0, e.offsetX, e.offsetY, drag.how)
        } else if (state.drag) {
            const t = transformOf(state.drag)
            state.drag = null
            if (t) run('transform', t)
        }
        drag = null
    })
    canvas.addEventListener('pointermove', e => {
        if (!drag) return
        const dx = e.clientX - drag.x
        const dy = e.clientY - drag.y
        drag.x = e.clientX
        drag.y = e.clientY
        if (drag.tool === 'select') {
            Object.assign(box.style, {left: `${Math.min(drag.x0, e.offsetX)}px`, top: `${Math.min(drag.y0, e.offsetY)}px`, width: `${Math.abs(e.offsetX - drag.x0)}px`, height: `${Math.abs(e.offsetY - drag.y0)}px`})
            box.hidden = false
        } else if (drag.tool) {
            state.drag.dx += dx
            state.drag.dy += dy
            points.dirty = true
        } else if (drag.pan) {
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
    window.addEventListener('keydown', e => {
        if (!state.editing || e.target instanceof HTMLSelectElement) return
        const key = e.key.toLowerCase()
        if (key === 'q') setTool('select')
        else if (key === 'w') setTool('move')
        else if (key === 'e') setTool('rotate')
        else if (key === 'r') setTool('scale')
        else if (e.key === 'Delete' || e.key === 'Backspace') run('delete')
        else if (key === 'a' && (e.ctrlKey || e.metaKey)) pickAll()
        else if (e.key === 'Escape') pickNone()
        else return
        e.preventDefault()
    })

    /** A drag of a tool's as what it does to the picked vertices. */
    function transformOf({tool, dx, dy}) {
        if (!dx && !dy) return null
        const {right, up, forward} = basis()
        if (tool === 'move') {
            const k = state.distance / canvas.clientHeight
            return {translate: [0, 1, 2].map(i => right[i] * dx * k - up[i] * dy * k)}
        }
        if (tool === 'scale') {
            const f = Math.exp(-dy * 0.005)
            return {scale: [f, f, f]}
        }
        // Turned about the view's axis: as Euler angles (about X, then Y, then Z).
        const a = dx * 0.01
        const [x, y, z] = forward
        const c = Math.cos(a)
        const s = Math.sin(a)
        const t = 1 - c
        const m = [
            [t * x * x + c, t * x * y - s * z, t * x * z + s * y],
            [t * x * y + s * z, t * y * y + c, t * y * z - s * x],
            [t * x * z - s * y, t * y * z + s * x, t * z * z + c],
        ]
        const ry = Math.asin(Math.max(-1, Math.min(1, -m[2][0])))
        const rx = Math.atan2(m[2][1], m[2][2])
        const rz = Math.atan2(m[1][0], m[0][0])
        return {rotate: [rx, ry, rz].map(r => r * 180 / Math.PI)}
    }

    /** A picked vertex where the drag going on puts it (its preview). */
    function previewOf(p, about, t) {
        if (!t) return p
        if (t.translate) return p.map((v, k) => v + t.translate[k])
        if (t.scale) return p.map((v, k) => about[k] + (v - about[k]) * t.scale[k])
        const [x, y, z] = t.rotate.map(d => d * Math.PI / 180)
        const l = p.map((v, k) => v - about[k])
        const rx = [l[0], l[1] * Math.cos(x) - l[2] * Math.sin(x), l[1] * Math.sin(x) + l[2] * Math.cos(x)]
        const ry = [rx[0] * Math.cos(y) + rx[2] * Math.sin(y), rx[1], -rx[0] * Math.sin(y) + rx[2] * Math.cos(y)]
        const rz = [ry[0] * Math.cos(z) - ry[1] * Math.sin(z), ry[0] * Math.sin(z) + ry[1] * Math.cos(z), ry[2]]
        return rz.map((v, k) => v + about[k])
    }

    // The vertices and the skeleton over the model, while editing.
    const points = (() => {
        if (!gl) return {draw() {}, dirty: false}
        const vs = `#version 300 es
in vec3 a_pos;
in vec4 a_color;
uniform mat4 u_mvp;
uniform float u_size;
out vec4 v_color;
void main() {
    gl_Position = u_mvp * vec4(a_pos, 1.0);
    gl_PointSize = u_size * a_color.a;
    v_color = vec4(a_color.rgb, 1.0);
}`
        const fs = `#version 300 es
precision mediump float;
in vec4 v_color;
out vec4 color;
void main() { color = v_color; }`
        const shader = (type, src) => {
            const s = gl.createShader(type)
            gl.shaderSource(s, src)
            gl.compileShader(s)
            return s
        }
        const p = gl.createProgram()
        gl.attachShader(p, shader(gl.VERTEX_SHADER, vs))
        gl.attachShader(p, shader(gl.FRAGMENT_SHADER, fs))
        gl.bindAttribLocation(p, 0, 'a_pos')
        gl.bindAttribLocation(p, 1, 'a_color')
        gl.linkProgram(p)
        const u = {mvp: gl.getUniformLocation(p, 'u_mvp'), size: gl.getUniformLocation(p, 'u_size')}
        const vao = gl.createVertexArray()
        const pos = gl.createBuffer()
        const col = gl.createBuffer()
        gl.bindVertexArray(vao)
        gl.bindBuffer(gl.ARRAY_BUFFER, pos)
        gl.enableVertexAttribArray(0)
        gl.vertexAttribPointer(0, 3, gl.FLOAT, false, 0, 0)
        gl.bindBuffer(gl.ARRAY_BUFFER, col)
        gl.enableVertexAttribArray(1)
        gl.vertexAttribPointer(1, 4, gl.FLOAT, false, 0, 0)
        gl.bindVertexArray(null)
        const me = {dirty: true, vertices: 0, bones: 0, lines: 0}
        me.build = () => {
            const ps = []
            const cs = []
            const about = state.drag ? middle() : null
            const t = state.drag ? transformOf(state.drag) : null
            for (const [g, p3] of state.mesh) {
                const picked = state.picked.get(g)
                for (let i = 0; i < p3.length / 3; i++) {
                    const on = picked?.has(i)
                    const v = [p3[i * 3], p3[i * 3 + 1], p3[i * 3 + 2]]
                    ps.push(...(on ? previewOf(v, about, t) : v))
                    cs.push(...(on ? [1, 0.25, 0.1, 1.6] : [0.35, 0.75, 1, 0.8]))
                }
            }
            me.vertices = ps.length / 3
            // Bones: their pivots, and a line to each one's parent.
            const bones = state.info?.bones ?? []
            for (const b of bones) {
                ps.push(...b.pivot)
                cs.push(...(b.kind === 'bone' ? [1, 0.85, 0.2, 2.2] : [0.6, 1, 0.4, 2.2]))
            }
            me.bones = bones.length
            for (const b of bones) {
                const parent = bones.find(x => x.name === b.parent)
                if (!parent) continue
                ps.push(...b.pivot, ...parent.pivot)
                cs.push(1, 0.85, 0.2, 1, 1, 0.85, 0.2, 1)
            }
            me.lines = (ps.length / 3 - me.vertices - me.bones) / 2
            gl.bindBuffer(gl.ARRAY_BUFFER, pos)
            gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(ps), gl.DYNAMIC_DRAW)
            gl.bindBuffer(gl.ARRAY_BUFFER, col)
            gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(cs), gl.DYNAMIC_DRAW)
            me.dirty = false
        }
        me.draw = mvp => {
            if (me.dirty) me.build()
            gl.useProgram(p)
            gl.uniformMatrix4fv(u.mvp, false, mvp)
            gl.uniform1f(u.size, 3 * (window.devicePixelRatio || 1))
            gl.bindVertexArray(vao)
            gl.disable(gl.DEPTH_TEST)
            gl.disable(gl.BLEND)
            gl.drawArrays(gl.LINES, me.vertices + me.bones, me.lines * 2)
            gl.drawArrays(gl.POINTS, 0, me.vertices + me.bones)
            gl.enable(gl.DEPTH_TEST)
            gl.bindVertexArray(null)
        }
        return me
    })()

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
        const mvp = matrix()
        const time = (state.playing ? now - state.start : state.paused) / 1000
        objects.animate = true
        objects.draw(mvp, time, {right, up, forward, view: forward, eye: e}, null, 12)
        if (state.editing) points.draw(mvp)
        state.drawn++
    }
    requestAnimationFrame(draw)

    /** What's shown, for the tests. */
    function say() {
        const i = state.info
        vscode.postMessage({
            type: 'rendered', error: i?.error ?? '', name: i?.name ?? '', sequence: i?.sequence ?? -1, sequences: (i?.sequences ?? []).map(s => s.name),
            geosets: objects?.models[0]?.geosets.length ?? 0, textures: (objects?.textures ?? []).length, missing: (i?.textures ?? []).filter(t => t.error).map(t => t.path),
            playing: state.playing, team: state.team, webgl: !!gl, editing: state.editing, tool: state.tool, picked: pickedCount(), vertices: [...state.mesh.values()].reduce((n, p) => n + p.length / 3, 0),
            bones: (i?.bones ?? []).length, said: state.said, busy: state.busy,
        })
    }

    const esc = s => String(s).replace(/[&<>"]/g, c => ({'&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;'})[c])

    window.addEventListener('message', ({data}) => {
        // For the tests: the camera turned as a drag would; vertices
        // picked as a box would (page pixels); a drag of a tool's; a
        // button of the panel; editing on or off.
        if (data.type === 'turn') {
            state.yaw = data.yaw ?? state.yaw
            state.pitch = data.pitch ?? state.pitch
            return
        }
        if (data.type === 'test') {
            if (data.editing !== undefined) setEditing(data.editing)
            if (data.pickAll) pickAll()
            if (data.box) pickBox(...data.box, data.how ?? 'set')
            if (data.drag) {
                const t = transformOf(data.drag)
                if (t) run('transform', t)
            }
            if (data.run) {
                if (data.bone) $('rig-bone').value = data.bone
                run(data.run)
            }
            return
        }
        if (data.type === 'edited') {
            state.busy = false
            state.said = data.ok ? data.said.join('; ') : data.error
            $('said').textContent = state.said
            $('said').classList.toggle('bad', !data.ok)
            if (!state.keep || !data.ok) state.picked.clear()
            showPicked()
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
        if (info.sequence === BIND_POSE) select.insertAdjacentHTML('afterbegin', `<option value="${BIND_POSE}">(as the file has it)</option>`)
        select.value = String(info.sequence)
        const rig = $('rig-bone')
        const kept = rig.value
        rig.innerHTML = (info.bones ?? []).map(b => `<option value="${esc(b.name)}">${esc(b.name)}${b.kind === 'helper' ? ' (helper)' : ''}</option>`).join('')
        if (kept) rig.value = kept
        const missing = info.textures.filter(t => t.error)
        $('about').textContent = `${info.name || ''} · v${info.version} · ${info.geosets} geosets, ${info.vertices} vertices, ${info.triangles} triangles, ${info.nodes} bones and helpers, ${info.textures.length} textures${missing.length ? ` (${missing.length} not found)` : ''}`
        $('about').title = missing.map(t => t.error).join('\n')
        if (objects) {
            const msg = EditorProtocol.decode(EditorProtocol.KIND.OBJECTS, data.body)
            objects.set(msg)
            place()
            state.mesh = new Map((msg.models[0]?.geosets ?? []).map(g => [g.index, g.positions]))
        }
        if (!state.framed) {
            frame()
            state.framed = true
        }
        state.start = performance.now()
        showPicked()
    })
    if (!gl) $('error').textContent = 'WebGL 2 is off here: the model can\'t be drawn.'
    setTool('select')
    vscode.postMessage({type: 'ready'})
})()
