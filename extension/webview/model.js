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
 * Two ways to change it, as Retera's Model Studio has (each change an
 * operation the viewer's process does on the text: the text changes, the
 * page draws it again from there, VS Code's undo takes it back):
 *
 * - Edit: the model as its file has it (no animation, every geoset), its
 *   vertices as points, its bones and helpers as points with lines to
 *   their parents. Q picks (a box dragged; Shift adds, Alt takes off; a
 *   click the nearest) vertices, or bones with B; W moves them in the
 *   picture's plane, E turns them about the view's axis, R scales them,
 *   each about the picked ones' middle (bones: their pivots). Delete
 *   deletes vertices with their triangles; the panel splits them off,
 *   puts team colour under them, makes their normals again or turns them
 *   round, gives them to a bone; adds a bone, puts bones under another.
 * - Animate: an animation at a frame (the line under the bar), its bones
 *   where they are then. Q picks bones; W, E and R set a key of theirs at
 *   the frame (translation, rotation, scaling: from its value there, in
 *   its parent's space); the panel deletes their keys at the frame.
 *
 * The mouse: a left drag turns about the model (editing, animating: the
 * tool's; a right drag turns), a right (or middle, or Shift+left) drag
 * moves along the picture (editing: middle, Shift+right), the wheel
 * brings it nearer; a double click looks at all of it again. A trackpad:
 * two fingers turn, with Shift move, a pinch brings it nearer.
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
        info: null, playing: true, team: 0, yaw: 0.5, pitch: 0.3, distance: 300, about: [0, 0, 0], pan: [0, 0], get target() { return EditorObjects.aim(this) }, start: performance.now(), paused: 0, framed: false, drawn: 0,
        // 'view', 'edit' or 'animate'; the tool; what's picked: vertices
        // (geoset index → set of vertex indices) or bones (names); each
        // geoset's vertices (index → positions); the animation shown
        // before editing; what the last change said.
        mode: 'view', tool: 'select', bones: false, picked: new Map(), pickedBones: new Set(), mesh: new Map(), before: -1, said: '', busy: false,
        // A drag of the tool's going on: its tool, how far (pixels).
        drag: null,
    }

    /**
     * What the view shows (View): the grid, the particles, the bones, the
     * attachments, the events, the collision shapes; the game's light of
     * the day (a tileset's: the sun moves round, so a side may be in
     * shadow) or the view's own (from about the camera), the time of day
     * going round; how fast it plays; a non-looping animation played round.
     */
    const show = {grid: true, particles: true, bones: false, attachments: false, events: false, collisions: false, gameLight: false, cycle: false, speed: 1, loopAll: false, camera: -1, sounds: true, volume: 0.5}
    try {
        Object.assign(show, JSON.parse(localStorage.getItem('wc3.model.show') ?? '{}'), {camera: -1})
    } catch {}
    const remember = () => {
        try {
            localStorage.setItem('wc3.model.show', JSON.stringify(show))
        } catch {}
    }
    /** The game's light of the day for things (the tileset's). */
    const light = new EditorLight.Light()
    light.setHours(12, 0)
    for (const key of ['grid', 'particles', 'bones', 'attachments', 'events', 'collisions', 'gameLight', 'cycle', 'loopAll', 'sounds']) {
        const el = $(`show-${key}`)
        el.checked = show[key]
        el.addEventListener('change', () => {
            show[key] = el.checked
            remember()
            points.dirty = true
            say()
        })
    }
    $('volume').value = String(show.volume)
    $('volume').addEventListener('input', () => {
        show.volume = Number($('volume').value)
        remember()
    })
    $('speed').value = String(show.speed)
    $('speed').addEventListener('change', () => setSpeed(Number($('speed').value)))
    $('hours').addEventListener('input', () => light.setHours(Number($('hours').value), performance.now() / 1000))
    $('tileset').addEventListener('change', () => vscode.postMessage({type: 'tileset', letter: $('tileset').value}))
    $('graphics').addEventListener('change', () => setGraphics($('graphics').value))
    /** The file as it is (''), or the game's SD or HD model of its name. */
    function setGraphics(g) {
        $('graphics').value = g
        vscode.postMessage({type: 'graphics', graphics: g})
    }
    $('camera').addEventListener('change', () => {
        show.camera = Number($('camera').value)
        say()
    })
    $('export-open').addEventListener('click', () => ($('export-menu').hidden = !$('export-menu').hidden))
    for (const format of ['gltf', 'classic', 'reforged']) {
        $(`export-${format}`).addEventListener('click', () => {
            $('export-menu').hidden = true
            vscode.postMessage({type: 'export', format})
        })
    }
    /**
     * The animations played over the one shown (Layers), as WhiteoutFlakes'
     * tracks: each its animation, its weight (0 to 1), the bone it's on
     * (and what's under it; all of the skeleton without), whether it goes
     * round. Not while editing or animating: what's set there is the
     * animation's own.
     */
    let layers = []
    let layersTimer = null
    function sendLayers() {
        clearTimeout(layersTimer)
        layersTimer = setTimeout(() => vscode.postMessage({type: 'layers', layers: state.mode === 'view' ? layers : []}), 120)
    }
    function showLayers() {
        const root = $('layers')
        const info = state.info
        if (!info?.sequences) return
        const seqOpts = sel => info.sequences.map((q, i) => `<option value="${i}"${i === sel ? ' selected' : ''}>${esc(q.name)}</option>`).join('')
        const boneOpts = sel => `<option value=""${!sel ? ' selected' : ''}>All</option>` + (info.bones ?? []).map(b => `<option value="${esc(b.name)}"${b.name === sel ? ' selected' : ''}>${esc(b.name)}</option>`).join('')
        root.innerHTML = layers.map((l, i) => `<span class="layer-row" data-i="${i}"><select data-k="sequence">${seqOpts(l.sequence)}</select>
<label title="How much of it">Weight <input type="range" data-k="weight" min="0" max="1" step="0.05" value="${l.weight}"><span class="w">${l.weight.toFixed(2)}</span></label>
<label title="The bone it's on, and what's under it">on <select data-k="root">${boneOpts(l.root)}</select></label>
<label><input type="checkbox" data-k="looping"${l.looping ? ' checked' : ''}>Loop</label>
<button data-k="remove" title="Take it off">×</button></span>`).join('') + `<button id="layer-add" title="Another animation over the one shown"><i class="fa-solid fa-plus"></i> Layer</button>${state.mode !== 'view' ? '<span class="note">Off while editing or animating</span>' : ''}`
        $('layer-add').addEventListener('click', () => {
            const attack = info.sequences.findIndex(q => /attack/i.test(q.name))
            layers.push({sequence: attack >= 0 ? attack : 0, weight: 1, root: null, looping: true})
            showLayers()
            sendLayers()
        })
    }
    $('layers').addEventListener('input', e => {
        const row = e.target.closest('.layer-row')
        if (!row) return
        const l = layers[Number(row.dataset.i)]
        const k = e.target.dataset.k
        if (k === 'weight') {
            l.weight = Number(e.target.value)
            row.querySelector('.w').textContent = l.weight.toFixed(2)
        } else if (k === 'sequence') l.sequence = Number(e.target.value)
        else if (k === 'root') l.root = e.target.value || null
        else if (k === 'looping') l.looping = e.target.checked
        sendLayers()
    })
    $('layers').addEventListener('click', e => {
        const row = e.target.closest('.layer-row')
        if (!row || e.target.dataset.k !== 'remove') return
        layers.splice(Number(row.dataset.i), 1)
        showLayers()
        sendLayers()
    })
    $('layers-open').addEventListener('click', () => {
        $('layers').hidden = !$('layers').hidden
        $('layers-open').classList.toggle('on', !$('layers').hidden)
        showLayers()
    })
    $('view-open').addEventListener('click', () => {
        $('view-options').hidden = !$('view-options').hidden
        $('view-open').classList.toggle('on', !$('view-options').hidden)
    })

    /** How fast it plays, the frame shown kept. */
    function setSpeed(v) {
        const ms = elapsed()
        show.speed = v > 0 ? v : 1
        remember()
        if (state.playing) state.start = performance.now() - ms / show.speed
    }

    /**
     * Milliseconds into the animation now: played (times the speed; a
     * non-looping one held at its end, unless played round), or where it
     * was stopped.
     */
    function elapsed() {
        if (!state.playing) return state.paused
        let ms = (performance.now() - state.start) * show.speed
        const q = state.info?.sequences?.[state.info.sequence]
        if (q && !q.looping && !show.loopAll) ms = Math.min(ms, Math.max(0, q.end - q.start - 1))
        return ms
    }

    for (const [i, [name]] of TEAMS.entries()) $('team').add(new Option(name, String(i)))
    $('team').addEventListener('change', () => {
        state.team = Number($('team').value)
        place()
        for (const id of ['materials', 'textures']) paintThumbs($(id))
    })
    $('sequence').addEventListener('change', () => vscode.postMessage({type: 'sequence', index: Number($('sequence').value)}))
    $('play').addEventListener('click', () => setPlaying(!state.playing))
    $('text').addEventListener('click', () => vscode.postMessage({type: 'openText'}))
    $('frame').addEventListener('click', frame)
    $('game').addEventListener('change', () => vscode.postMessage({type: 'game', folder: $('game').value}))
    $('game-browse').addEventListener('click', () => vscode.postMessage({type: 'game'}))
    $('edit').addEventListener('click', () => setMode(state.mode === 'edit' ? 'view' : 'edit'))
    $('animate').addEventListener('click', () => setMode(state.mode === 'animate' ? 'view' : 'animate'))
    for (const tool of ['select', 'move', 'rotate', 'scale']) $(`tool-${tool}`).addEventListener('click', () => setTool(tool))
    $('pick-bones').addEventListener('click', () => setPickBones(!state.bones))
    for (const [id, what] of [['do-delete', 'delete'], ['do-split', 'split'], ['do-team', 'team'], ['do-normals', 'normals'], ['do-flip', 'flip'], ['do-rig', 'rig'], ['do-add-bone', 'addBone'], ['do-parent', 'parent'], ['do-delete-bones', 'deleteBones'], ['do-key-delete', 'keyDelete']]) {
        $(id).addEventListener('click', () => run(what))
    }
    $('do-all').addEventListener('click', () => pickAll())
    $('do-none').addEventListener('click', () => pickNone())
    $('timeline').addEventListener('input', () => setFrame(Number($('timeline').value)))

    function setMode(mode) {
        const was = state.mode
        // What's changed is the file's: the game's model left.
        if (mode !== 'view' && state.info?.graphics) setGraphics('')
        state.mode = mode
        document.body.classList.toggle('editing', mode === 'edit')
        document.body.classList.toggle('animating', mode === 'animate')
        $('edit').classList.toggle('on', mode === 'edit')
        $('animate').classList.toggle('on', mode === 'animate')
        $('sequence').disabled = mode === 'edit'
        if (mode === 'edit') {
            if (was !== 'edit') state.before = state.info?.sequence ?? -1
            vscode.postMessage({type: 'sequence', index: BIND_POSE})
        } else if (was === 'edit') vscode.postMessage({type: 'sequence', index: state.before})
        if (mode === 'animate') setPlaying(false)
        state.picked.clear()
        state.pickedBones.clear()
        showPicked()
        materials()
        particles()
        sequencesPanel()
        if (layers.length) {
            sendLayers()
            showLayers()
        }
    }

    function setTool(tool) {
        state.tool = tool
        for (const t of ['select', 'move', 'rotate', 'scale']) $(`tool-${t}`).classList.toggle('on', t === tool)
    }

    function setPickBones(on) {
        state.bones = on
        $('pick-bones').classList.toggle('on', on)
        document.body.classList.toggle('bones', on)
        showPicked()
    }

    /** Is the animation shown one played once (not looping, not played round)? */
    function once() {
        const q = state.info?.sequences?.[state.info.sequence]
        return !!q && !q.looping && !show.loopAll
    }

    function setPlaying(on) {
        if (on === state.playing) return
        if (!on) state.paused = elapsed()
        // Played again from its start when it's one played once that ended.
        const b = bounds()
        if (on && once() && b && state.paused >= b.end - b.start - 1) state.paused = 0
        state.playing = on
        if (on) state.start = performance.now() - state.paused / show.speed
        $('play').innerHTML = on ? '<i class="fa-solid fa-pause"></i>' : '<i class="fa-solid fa-play"></i>'
        askAt()
        say()
    }

    /** The animation's frames baked: its skeleton's, or none. */
    function timeline() {
        return state.info?.skeleton ?? null
    }

    /** The animation's first and last frames, or null. */
    function bounds() {
        const q = state.info?.sequences?.[state.info.sequence]
        return q ? {start: q.start, end: q.end} : null
    }

    /**
     * The frame shown now: its index among the frames the view has (one,
     * when it's the frame exactly), and the model's frame.
     */
    function now() {
        const b = bounds()
        const tl = timeline()
        if (!b || !tl) return {index: 0, frame: b?.start ?? 0}
        if (!state.playing) {
            const frame = Math.round(b.start + state.paused)
            if (state.info.at !== null && state.info.at !== undefined) return {index: 0, frame}
            const fps = tl.step > 0 ? 1000 / tl.step : 30
            return {index: Math.min(tl.frames - 1, Math.floor(state.paused / 1000 * fps)), frame}
        }
        const ms = elapsed()
        const fps = tl.step > 0 ? 1000 / tl.step : 30
        const index = ((Math.floor(ms / 1000 * fps) % tl.frames) + tl.frames) % tl.frames
        return {index, frame: Math.round(tl.start + index * tl.step)}
    }

    /** Still: the frame shown asked for exactly; playing: the animation. */
    let atTimer = null
    function askAt() {
        clearTimeout(atTimer)
        atTimer = setTimeout(() => {
            const b = bounds()
            // (Waited for: answered though it's how it is already.)
            vscode.postMessage({type: 'at', frame: state.playing || !b || state.mode === 'edit' ? null : Math.round(b.start + state.paused), again: !!state.whenPlayed})
        }, 60)
    }

    /** Shows the model's frame `f` of the animation, still. */
    function setFrame(f) {
        const b = bounds()
        if (!b) return
        setPlaying(false)
        state.paused = Math.max(0, Math.min(f, b.end) - b.start)
        askAt()
        showFrame()
        points.dirty = true
    }

    function showFrame() {
        const b = bounds()
        const {frame: f} = now()
        $('timeline').min = String(b?.start ?? 0)
        $('timeline').max = String(b?.end ?? 0)
        if (!state.playing) $('timeline').value = String(f)
        $('frame-at').textContent = b ? `frame ${f}` : ''
    }

    /** The one model where it is, in the player's colour. */
    function place() {
        if (!objects?.models.length) return
        // `placed::INSTANCE` floats.
        const one = new Float32Array(EditorObjects.INSTANCE)
        one.set([1, 1, 1], 4)
        one.set([1, 1, 1], 7)
        one.set(TEAMS[state.team][1].map(v => v / 255), 10)
        objects.setInstances([one])
    }

    /**
     * All of it in view, turned about its own axis; `still` (a preview's
     * square, never turned): in the middle of the view.
     */
    function frame(still = false) {
        const info = state.info ?? {min: [-50, -50, -50], max: [50, 50, 50]}
        const {target, min, max} = still ? {...info, target: info.min.map((v, k) => (v + info.max[k]) / 2)} : EditorObjects.about(state.box ?? [info.min, info.max])
        state.about = target
        state.pan = [0, 0]
        const size = Math.hypot(max[0] - min[0], max[1] - min[1], max[2] - min[2]) / 2
        const radius = size > 0.001 ? size : 1
        state.distance = radius / Math.sin(30 * Math.PI / 180) * 1.1
    }

    function eye() {
        const {yaw, pitch, distance, target} = state
        return [target[0] + Math.cos(pitch) * Math.cos(yaw) * distance, target[1] + Math.cos(pitch) * Math.sin(yaw) * distance, target[2] + Math.sin(pitch) * distance]
    }

    function basis() {
        const cam = state.info?.cameras?.[show.camera]
        const e = cam ? cam.position : eye()
        const target = cam ? cam.target : state.target
        const view = target.map((v, i) => v - e[i])
        const l = Math.hypot(...view) || 1
        const forward = view.map(v => v / l)
        const r = [forward[1], -forward[0], 0]
        const rl = Math.hypot(...r) || 1
        const right = r.map(v => v / rl)
        const up = [right[1] * forward[2] - right[2] * forward[1], right[2] * forward[0] - right[0] * forward[2], right[0] * forward[1] - right[1] * forward[0]]
        return {forward, right, up, eye: e}
    }

    /** The picture's matrix now: the view's camera, or the model's picked. */
    function matrix() {
        const cam = state.info?.cameras?.[show.camera]
        if (cam) {
            const aspect = state.aspect ?? canvas.clientWidth / Math.max(canvas.clientHeight, 1)
            // Its angle is the diagonal's, shared out as an angle. A portrait's
            // square (`square` below): the angle of the square in the view's
            // middle, however wide the view.
            const square = cam.fov / Math.SQRT2
            const high = !state.portrait ? cam.fov / Math.hypot(1, aspect) : aspect >= 1 ? square : 2 * Math.atan(Math.tan(square / 2) / aspect)
            const projection = mat4.perspective(high, aspect, Math.max(cam.near, 0.1), Math.max(cam.far, cam.near + 1))
            return mat4.multiply(projection, mat4.lookAt(cam.position, cam.target, [0, 0, 1]))
        }
        const {eye: e} = basis()
        // (A tiny model's, some hundredths across: nearer than a tenth.)
        const near = Math.max(state.distance / 1000, Math.min(0.1, state.distance / 20))
        const projection = mat4.perspective(60 * Math.PI / 180, state.aspect ?? canvas.clientWidth / Math.max(canvas.clientHeight, 1), near, state.distance * 20 + Math.min(1000, state.distance * 1000))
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

    /** Are bones what's picked now (rather than vertices)? */
    const pickingBones = () => state.mode === 'animate' || (state.mode === 'edit' && state.bones)

    /**
     * Each bone and helper with where it is now: its pivot (editing), or
     * the frame's place (played, animated); `hidden`: all that hangs on it
     * isn't seen then.
     */
    function bonePoints() {
        const bones = state.info?.bones ?? []
        const tl = timeline()
        if (state.mode === 'edit' || !tl) return bones.map(b => ({b, p: b.pivot}))
        const {index} = now()
        const hidden = new Set(tl.hidden?.[index])
        return bones.map((b, i) => {
            const at = (index * bones.length + i) * 3
            return {b, p: tl.points.slice(at, at + 3), hidden: hidden.has(i)}
        })
    }

    // Picking.
    function pickBox(x0, y0, x1, y1, how) {
        const mvp = matrix()
        const [ax, bx, ay, by] = [Math.min(x0, x1), Math.max(x0, x1), Math.min(y0, y1), Math.max(y0, y1)]
        const click = bx - ax < 4 && by - ay < 4
        let nearest = null
        const consider = (p, d) => {
            if (!p) return false
            if (click) {
                const dist = Math.hypot(p[0] - x0, p[1] - y0)
                if (dist < 10 && (!nearest || dist < nearest.dist)) nearest = {...d, dist}
                return false
            }
            return p[0] >= ax && p[0] <= bx && p[1] >= ay && p[1] <= by
        }
        if (pickingBones()) {
            if (how === 'set') state.pickedBones.clear()
            for (const {b, p, hidden} of bonePoints()) {
                if (!hidden && consider(project(mvp, ...p), {name: b.name})) markBone(b.name, how)
            }
            if (nearest) markBone(nearest.name, how)
        } else {
            if (how === 'set') state.picked.clear()
            for (const [g, pos] of state.mesh) {
                for (let i = 0; i < pos.length / 3; i++) {
                    if (consider(project(mvp, pos[i * 3], pos[i * 3 + 1], pos[i * 3 + 2]), {g, i})) mark(g, i, how)
                }
            }
            if (nearest) mark(nearest.g, nearest.i, how)
        }
        showPicked()
    }

    function mark(g, i, how) {
        if (!state.picked.has(g)) state.picked.set(g, new Set())
        if (how === 'remove') state.picked.get(g).delete(i)
        else state.picked.get(g).add(i)
    }

    function markBone(name, how) {
        if (how === 'remove') state.pickedBones.delete(name)
        else state.pickedBones.add(name)
    }

    function pickAll() {
        if (pickingBones()) for (const b of state.info?.bones ?? []) state.pickedBones.add(b.name)
        else for (const [g, pos] of state.mesh) state.picked.set(g, new Set(Array.from({length: pos.length / 3}, (_, i) => i)))
        showPicked()
    }

    function pickNone() {
        state.picked.clear()
        state.pickedBones.clear()
        showPicked()
    }

    function pickedCount() {
        let n = 0
        for (const s of state.picked.values()) n += s.size
        return n
    }

    function showPicked() {
        for (const [g, s] of [...state.picked]) if (!s.size || !state.mesh.has(g)) state.picked.delete(g)
        const names = new Set((state.info?.bones ?? []).map(b => b.name))
        for (const n of [...state.pickedBones]) if (!names.has(n)) state.pickedBones.delete(n)
        const n = pickedCount()
        const nb = state.pickedBones.size
        $('picked').textContent = pickingBones()
            ? (nb ? `${nb} bone${nb > 1 ? 's' : ''} picked: ${[...state.pickedBones].slice(0, 3).join(', ')}${nb > 3 ? ' …' : ''}` : 'No bone picked: Q and click one')
            : (n ? `${n} vertices picked in ${state.picked.size} geoset${state.picked.size > 1 ? 's' : ''}` : 'Nothing picked: Q and drag a box')
        for (const id of ['do-delete', 'do-split', 'do-team', 'do-normals', 'do-flip', 'do-rig']) $(id).disabled = !n || state.busy || pickingBones()
        $('do-parent').disabled = !nb || state.busy
        $('do-key-delete').disabled = !nb || state.busy
        $('do-add-bone').disabled = state.busy
        points.dirty = true
        say()
    }

    /** The middle of the box of points. */
    function middleOf(list) {
        const min = [Infinity, Infinity, Infinity]
        const max = [-Infinity, -Infinity, -Infinity]
        for (const p of list) for (let k = 0; k < 3; k++) {
            min[k] = Math.min(min[k], p[k])
            max[k] = Math.max(max[k], p[k])
        }
        return list.length ? min.map((v, k) => (v + max[k]) / 2) : [...state.target]
    }

    function pickedVertexPoints() {
        const out = []
        for (const [g, s] of state.picked) {
            const pos = state.mesh.get(g)
            for (const i of s) out.push([pos[i * 3], pos[i * 3 + 1], pos[i * 3 + 2]])
        }
        return out
    }

    function pickedBonePoints() {
        return bonePoints().filter(({b}) => state.pickedBones.has(b.name))
    }

    /** The middle of what's picked. */
    function middle() {
        return pickingBones() ? middleOf(pickedBonePoints().map(x => x.p)) : middleOf(pickedVertexPoints())
    }

    /** Each geoset's picked vertices, in order. */
    function byGeoset() {
        return [...state.picked].map(([g, s]) => [g, [...s].sort((a, b) => a - b)])
    }

    /** The operations for `what`, sent; the picks kept when they stay. */
    function run(what, extra = {}) {
        if (state.busy) return
        const ops = []
        const groups = byGeoset()
        const bones = [...state.pickedBones]
        let keep = false
        if (what === 'transform' && state.mode === 'animate') {
            const {frame: f} = now()
            for (const node of bones) {
                if (extra.translate) ops.push({op: 'key_move', node, frame: f, by: extra.translate})
                else if (extra.angle !== undefined) ops.push({op: 'key_turn', node, frame: f, axis: extra.axis, angle: extra.angle})
                else if (extra.scale) ops.push({op: 'key_scale', node, frame: f, factor: extra.scale[0]})
            }
            keep = true
        } else if (what === 'transform' && pickingBones()) {
            const about = middle()
            for (const {b, p} of pickedBonePoints()) ops.push({op: 'set_pivot', node: b.name, pivot: previewOf(p, about, extra)})
            keep = true
        } else if (what === 'transform') {
            const about = middle()
            const {translate, scale, rotate} = extra
            for (const [g, vertices] of groups) ops.push({op: 'transform_vertices', geoset: g, vertices, about, ...(translate && {translate}), ...(scale && {scale}), ...(rotate && {rotate})})
            keep = true
        } else if (what === 'delete') {
            for (const [g, vertices] of groups) ops.push({op: 'delete_vertices', geoset: g, vertices})
        } else if (what === 'split') {
            // From the last: the geosets before keep their indices.
            for (const [g, vertices] of groups.reverse()) ops.push({op: 'split_geoset', geoset: g, vertices})
        } else if (what === 'team') {
            for (const [g, vertices] of groups.reverse()) ops.push({op: 'add_team_color', geoset: g, vertices: vertices.length === state.mesh.get(g).length / 3 ? null : vertices})
        } else if (what === 'normals') {
            for (const [g] of groups) ops.push({op: 'recalculate_normals', geoset: g})
            keep = true
        } else if (what === 'flip') {
            for (const [g] of groups) ops.push({op: 'flip_normals', geoset: g, faces: true})
            keep = true
        } else if (what === 'rig') {
            const bone = $('rig-bone').value
            if (bone) for (const [g, vertices] of groups) ops.push({op: 'rig', geoset: g, vertices, bones: [bone]})
            keep = true
        } else if (what === 'addBone') {
            // At the picked vertices' middle (or the bones', or where the view looks), under the one bone picked.
            const name = $('bone-name').value.trim() || nextName()
            const pivot = pickedCount() ? middleOf(pickedVertexPoints()) : bones.length ? middle() : [...state.target]
            ops.push({op: 'add_bone', name, parent: bones.length === 1 ? bones[0] : null, pivot})
            $('bone-name').value = ''
        } else if (what === 'parent') {
            const parent = $('parent-bone').value || null
            for (const node of bones) if (node !== parent) ops.push({op: 'set_parent', node, parent})
            keep = true
        } else if (what === 'deleteBones') {
            // Each by name: the ids after it change with each.
            for (const node of bones) ops.push({op: 'delete_node', name: node, rebind: true})
            state.pickedBones.clear()
        } else if (what === 'keyDelete') {
            const {frame: f} = now()
            for (const node of bones) ops.push({op: 'key_delete', node, frame: f})
            keep = true
        }
        if (!ops.length) return
        state.busy = true
        state.keep = keep
        vscode.postMessage({type: 'edit', ops})
        showPicked()
    }

    /** A new bone's name: `Bone_New`, then numbered. */
    function nextName() {
        const names = new Set((state.info?.bones ?? []).map(b => b.name))
        for (let i = 1; ; i++) {
            const n = i === 1 ? 'Bone_New' : `Bone_New${i}`
            if (!names.has(n)) return n
        }
    }

    // The mouse.
    let drag = null
    const box = $('box')
    const changing = () => state.mode === 'edit' || state.mode === 'animate'
    const anyPicked = () => (pickingBones() ? state.pickedBones.size : pickedCount()) > 0
    canvas.addEventListener('contextmenu', e => e.preventDefault())
    canvas.addEventListener('pointerdown', e => {
        const toolDrag = changing() && e.button === 0 && !e.shiftKey
        drag = {x: e.clientX, y: e.clientY, x0: e.offsetX, y0: e.offsetY, tool: toolDrag ? state.tool : null, pan: changing() ? e.button === 1 || (e.button === 2 && e.shiftKey) : e.button !== 0 || e.shiftKey, how: e.altKey ? 'remove' : e.shiftKey ? 'add' : 'set'}
        if (changing() && state.tool === 'select' && e.button === 0 && e.shiftKey) {
            drag.tool = 'select'
            drag.how = 'add'
        }
        if (drag.tool && drag.tool !== 'select') {
            if (!anyPicked()) drag.tool = null
            else {
                if (state.mode === 'animate') setPlaying(false)
                state.drag = {tool: drag.tool, dx: 0, dy: 0}
            }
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
            pan(dx, dy)
        } else turn(dx, dy)
    })
    function pan(dx, dy) {
        const k = state.distance / canvas.clientHeight
        state.pan = [state.pan[0] - dx * k, state.pan[1] + dy * k]
    }
    function turn(dx, dy) {
        // Turning: the view's own camera again.
        if (show.camera >= 0) {
            show.camera = -1
            $('camera').value = '-1'
        }
        state.yaw -= dx * 0.01
        state.pitch = Math.max(-1.5, Math.min(1.5, state.pitch + dy * 0.01))
    }
    Gestures.listen(canvas, {
        zoom: k => { state.distance = Math.max(0.01, state.distance * Math.exp(k)) },
        scroll: (dx, dy, e) => e.shiftKey ? pan(dx, dy) : turn(dx * 0.5, dy * 0.5),
    })
    canvas.addEventListener('dblclick', () => frame())
    window.addEventListener('keydown', e => {
        if (!changing() || e.target instanceof HTMLSelectElement || e.target instanceof HTMLInputElement) return
        const key = e.key.toLowerCase()
        if (key === 'q') setTool('select')
        else if (key === 'w') setTool('move')
        else if (key === 'e') setTool('rotate')
        else if (key === 'r') setTool('scale')
        else if (key === 'b' && state.mode === 'edit') setPickBones(!state.bones)
        else if ((e.key === 'Delete' || e.key === 'Backspace') && !pickingBones()) run('delete')
        else if ((e.key === 'Delete' || e.key === 'Backspace') && state.mode === 'animate') run('keyDelete')
        else if (key === 'a' && (e.ctrlKey || e.metaKey)) pickAll()
        else if (e.key === 'Escape') pickNone()
        else if (state.mode === 'animate' && (e.key === 'ArrowLeft' || e.key === 'ArrowRight')) {
            const tl = timeline()
            if (tl) setFrame(now().frame + (e.key === 'ArrowLeft' ? -1 : 1) * Math.max(1, Math.round(tl.step)))
        } else return
        e.preventDefault()
    })

    /**
     * A drag of a tool's as what it does: `translate` (the world's), a
     * uniform `scale`, or a turn about the view's axis (`axis`, `angle`
     * in degrees; `rotate` the same as Euler angles about X, then Y, then Z).
     */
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
        return {rotate: [rx, ry, rz].map(r => r * 180 / Math.PI), axis: forward, angle: a * 180 / Math.PI}
    }

    /** A point where a transform puts it, about `about`. */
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

    /** Where an extra's point `p` is now: its parent's matrix of the frame shown (rows of four), or as it is. */
    function extraAt(i, p) {
        const tl = timeline()
        const n = state.info?.extras?.length ?? 0
        if (!tl?.extras?.length || state.mode === 'edit') return p
        const at = (now().index * n + i) * 12
        const m = tl.extras.slice(at, at + 12)
        return [0, 1, 2].map(r => m[r * 4] * p[0] + m[r * 4 + 1] * p[1] + m[r * 4 + 2] * p[2] + m[r * 4 + 3])
    }

    /** The lines of a collision shape (its corners or middle, a radius). */
    function shapeLines(e, at) {
        const out = []
        const ring = (c, r, axis) => {
            const n = 24
            for (let k = 0; k < n; k++) {
                const p = a => axis === 'z' ? [c[0] + r * Math.cos(a), c[1] + r * Math.sin(a), c[2]] : axis === 'y' ? [c[0] + r * Math.cos(a), c[1], c[2] + r * Math.sin(a)] : [c[0], c[1] + r * Math.cos(a), c[2] + r * Math.sin(a)]
                out.push([p(k / n * 2 * Math.PI), p((k + 1) / n * 2 * Math.PI)])
            }
        }
        const [v0, v1] = e.vertices
        if (!v0) return out
        // A box; the game's version's 1 and 3 (a vertex of x and y alone,
        // what they are in the game not known) as a box of what's given.
        if (e.shape === 0 || e.shape === 1 || (e.shape !== 2 && !v1)) {
            const lo = v0.map((v, k) => Math.min(v, (v1 ?? v0)[k]))
            const hi = v0.map((v, k) => Math.max(v, (v1 ?? v0)[k]))
            const c = (x, y, z) => [x ? hi[0] : lo[0], y ? hi[1] : lo[1], z ? hi[2] : lo[2]]
            for (const [a, b] of [[[0, 0, 0], [1, 0, 0]], [[0, 1, 0], [1, 1, 0]], [[0, 0, 1], [1, 0, 1]], [[0, 1, 1], [1, 1, 1]], [[0, 0, 0], [0, 1, 0]], [[1, 0, 0], [1, 1, 0]], [[0, 0, 1], [0, 1, 1]], [[1, 0, 1], [1, 1, 1]], [[0, 0, 0], [0, 0, 1]], [[1, 0, 0], [1, 0, 1]], [[0, 1, 0], [0, 1, 1]], [[1, 1, 0], [1, 1, 1]]]) out.push([c(...a), c(...b)])
        } else if (e.shape === 2) {
            for (const axis of ['x', 'y', 'z']) ring(v0, e.radius, axis)
        } else {
            ring(v0, e.radius, 'z')
            ring(v1, e.radius, 'z')
            for (let k = 0; k < 4; k++) {
                const a = k / 4 * 2 * Math.PI
                out.push([[v0[0] + e.radius * Math.cos(a), v0[1] + e.radius * Math.sin(a), v0[2]], [v1[0] + e.radius * Math.cos(a), v1[1] + e.radius * Math.sin(a), v1[2]]])
            }
        }
        return out.map(([a, b]) => [at(a), at(b)])
    }

    // What's drawn with the model: the grid under it; the vertices
    // (editing), the skeleton, the attachments and events, the collision
    // shapes over it.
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
            const sh = gl.createShader(type)
            gl.shaderSource(sh, src)
            gl.compileShader(sh)
            return sh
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
        const me = {dirty: true, lines: 0, grid: 0, points: 0, index: -1, labels: []}
        me.build = () => {
            const lp = []
            const lc = []
            const pp = []
            const pc = []
            const line = (a, b, c) => {
                lp.push(...a, ...b)
                lc.push(...c, 1, ...c, 1)
            }
            const point = (q, c, size) => {
                pp.push(...q)
                pc.push(...c, size)
            }
            const labels = []
            // The grid: on the ground, 32 apart, every fourth brighter.
            if (show.grid) {
                const {min, max} = state.info ?? {min: [-64, -64, 0], max: [64, 64, 0]}
                const r = Math.ceil(Math.max(64, ...min.map(Math.abs), ...max.map(Math.abs)) * 1.5 / 128) * 128
                for (let k = -r; k <= r; k += 32) {
                    const c = k === 0 ? [0.55, 0.55, 0.6] : k % 128 === 0 ? [0.35, 0.36, 0.4] : [0.22, 0.23, 0.26]
                    line([k, -r, 0], [k, r, 0], c)
                    line([-r, k, 0], [r, k, 0], c)
                }
            }
            // The grid's lines first: drawn behind what's nearer.
            const gridVertices = lp.length / 3
            const about = state.drag ? middle() : null
            const t = state.drag ? transformOf(state.drag) : null
            const moving = !!t && !pickingBones()
            if (state.mode === 'edit') {
                for (const [g, p3] of state.mesh) {
                    const picked = state.picked.get(g)
                    for (let i = 0; i < p3.length / 3; i++) {
                        const on = picked?.has(i)
                        const v = [p3[i * 3], p3[i * 3 + 1], p3[i * 3 + 2]]
                        point(on && moving ? previewOf(v, about, t) : v, on ? [1, 0.25, 0.1] : [0.35, 0.75, 1], on ? 1.6 : 0.8)
                    }
                }
            }
            // Bones: where they are; the picked ones lighter (and where the drag puts them).
            if (changing() || show.bones) {
                // (Nothing seen on it: not drawn, unless it's picked.)
                const list = bonePoints().filter(({b, hidden}) => !hidden || (changing() && state.pickedBones.has(b.name)))
                const at = new Map()
                for (const {b, p: q0} of list) {
                    const on = state.pickedBones.has(b.name)
                    const q = on && t && pickingBones() && !t.angle ? previewOf(q0, about, t) : q0
                    at.set(b.name, q)
                    point(q, on ? [1, 0.3, 0.1] : b.kind === 'bone' ? [1, 0.85, 0.2] : [0.6, 1, 0.4], on ? 3.2 : 2.2)
                }
                for (const {b} of list) {
                    const parent = at.get(b.parent)
                    if (parent) line(at.get(b.name), parent, [1, 0.85, 0.2])
                }
            }
            const {frame: f} = now()
            for (const [i, e] of (state.info?.extras ?? []).entries()) {
                const at = q => extraAt(i, q)
                if (e.kind === 'attachment' && show.attachments) {
                    const q = at(e.pivot)
                    point(q, [0.3, 0.9, 1], 3)
                    labels.push({p: q, text: e.name, kind: 'attachment'})
                } else if (e.kind === 'event' && show.events) {
                    const q = at(e.pivot)
                    // Lit while one of its frames is about now.
                    const firing = !e.global && e.frames.some(k => Math.abs(k - f) < 120)
                    point(q, firing ? [1, 1, 0.3] : [1, 0.5, 0.9], firing ? 5 : 3)
                    labels.push({p: q, text: e.name, kind: firing ? 'event firing' : 'event'})
                } else if (e.kind === 'collision' && show.collisions) {
                    for (const [a, b] of shapeLines(e, at)) line(a, b, [1, 0.35, 0.35])
                }
            }
            me.labels = labels
            me.lines = lp.length / 3
            me.grid = gridVertices
            me.points = pp.length / 3
            gl.bindBuffer(gl.ARRAY_BUFFER, pos)
            gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([...lp, ...pp]), gl.DYNAMIC_DRAW)
            gl.bindBuffer(gl.ARRAY_BUFFER, col)
            gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([...lc, ...pc]), gl.DYNAMIC_DRAW)
            me.dirty = false
        }
        // Two parts: the grid before the model (its translucent layers,
        // which write no depth, blended over it, not under it), the rest
        // after it, over everything.
        me.draw = (mvp, part) => {
            // Played, what moves moves with the frame.
            const index = timeline() ? now().index : -1
            if (me.dirty || index !== me.index) {
                me.index = index
                me.build()
            }
            const grid = part === 'grid'
            if (grid ? !me.grid : me.lines === me.grid && !me.points) {
                if (!grid) showLabels(mvp, me.labels)
                return
            }
            gl.useProgram(p)
            gl.uniformMatrix4fv(u.mvp, false, mvp)
            gl.uniform1f(u.size, 3 * (window.devicePixelRatio || 1))
            gl.bindVertexArray(vao)
            gl.disable(gl.BLEND)
            if (grid) {
                // As deep as it is: the model's opaque parts hide it.
                gl.enable(gl.DEPTH_TEST)
                gl.depthMask(true)
                gl.drawArrays(gl.LINES, 0, me.grid)
                gl.bindVertexArray(null)
                return
            }
            gl.disable(gl.DEPTH_TEST)
            gl.drawArrays(gl.LINES, me.grid, me.lines - me.grid)
            gl.drawArrays(gl.POINTS, me.lines, me.points)
            gl.enable(gl.DEPTH_TEST)
            gl.bindVertexArray(null)
            showLabels(mvp, me.labels)
        }
        return me
    })()

    /** The attachments' and events' names where they are. */
    function showLabels(mvp, labels) {
        const root = $('labels')
        while (root.children.length < labels.length) root.appendChild(document.createElement('span'))
        ;[...root.children].forEach((el, i) => {
            const l = labels[i]
            const q = l && project(mvp, ...l.p)
            el.hidden = !q
            if (!q) return
            el.textContent = l.text
            el.className = l.kind
            el.style.left = `${q[0] + 6}px`
            el.style.top = `${q[1] - 8}px`
        })
    }

    /**
     * The events' sounds (`SNDx`: the game's `AnimSounds.slk` row of
     * them, the viewer's process says): each played as an animation
     * played passes its frame, a file of its at random, its pitch varied
     * as the row says, at its volume (times View's). The files asked for
     * once each.
     */
    const sound = {ctx: null, buffers: new Map(), waiting: new Map(), last: null, played: 0, asked: 0, failed: ''}
    function audio() {
        if (!sound.ctx) {
            try {
                sound.ctx = new AudioContext()
            } catch {
                return null
            }
        }
        if (sound.ctx.state === 'suspended') sound.ctx.resume().catch(() => {})
        return sound.ctx
    }
    function bufferOf(file) {
        if (sound.buffers.has(file)) return Promise.resolve(sound.buffers.get(file))
        if (!sound.waiting.has(file)) {
            sound.asked++
            sound.waiting.set(file, new Promise(resolve => {
                sound.resolve = sound.resolve ?? new Map()
                sound.resolve.set(file, resolve)
                vscode.postMessage({type: 'sound', path: file})
            }))
        }
        return sound.waiting.get(file)
    }
    function play(e) {
        const s = e.sound
        const ctx = audio()
        if (!s || !ctx) return
        const file = s.files[Math.floor(Math.random() * s.files.length)]
        sound.played++
        bufferOf(file).then(buffer => {
            if (!buffer) return
            const src = ctx.createBufferSource()
            src.buffer = buffer
            src.playbackRate.value = Math.max(0.1, s.pitch * (1 + (Math.random() * 2 - 1) * s.variance))
            const gain = ctx.createGain()
            gain.gain.value = s.volume * show.volume
            src.connect(gain).connect(ctx.destination)
            src.start()
        })
    }
    /** The events whose frames the animation went past since last time. */
    function soundEvents() {
        const q = state.info?.sequences?.[state.info.sequence]
        if (!q || !state.playing || state.mode === 'edit' || !show.sounds) {
            sound.last = null
            return
        }
        const length = Math.max(1, q.end - q.start)
        const now = elapsed() % (length + 1)
        const last = sound.last
        sound.last = now
        if (last === null || now === last) return
        const passed = f => (now > last ? f > last && f <= now : f > last || f <= now)
        for (const e of state.info.extras ?? []) {
            if (e.kind !== 'event' || !e.sound || e.global) continue
            if (e.frames.some(f => f >= q.start && f <= q.end && passed(f - q.start))) play(e)
        }
    }

    // Frames: the animation recorded inside a frame set over the view (no
    // cutting by itself: effects may fly far), its frame rate set; an
    // animated WebP with its transparency (the page encodes each frame as a
    // WebP still, the extension makes them an animation), or PNGs, a sheet,
    // a GIF (the viewer's process). Drawn at the view's own pixels times a
    // scale, multisampled as the view is.

    /** The frame over the view: its place as parts of the view (kept). */
    const frameBox = (() => {
        try {
            const b = JSON.parse(localStorage.getItem('wc3.model.frame') ?? 'null')
            if (b && [b.x, b.y, b.w, b.h].every(v => typeof v === 'number')) return b
        } catch {}
        return {x: 0.25, y: 0.1, w: 0.5, h: 0.8}
    })()
    const keepBox = () => {
        try {
            localStorage.setItem('wc3.model.frame', JSON.stringify(frameBox))
        } catch {}
    }
    /** The frame in the view's CSS pixels. */
    function boxPixels() {
        const r = canvas.getBoundingClientRect()
        return {x: frameBox.x * r.width, y: frameBox.y * r.height, w: frameBox.w * r.width, h: frameBox.h * r.height, vw: r.width, vh: r.height}
    }
    function placeBox() {
        const el = $('frame-box')
        if (el.hidden) return
        const b = boxPixels()
        Object.assign(el.style, {left: `${b.x}px`, top: `${b.y}px`, width: `${b.w}px`, height: `${b.h}px`})
        const scale = Number($('frames-scale').value) || 1
        const dpr = window.devicePixelRatio || 1
        $('frames-px').textContent = `${Math.round(b.w * dpr * scale)}×${Math.round(b.h * dpr * scale)} px`
    }
    function setFraming(on) {
        $('frame-box').hidden = !on
        $('frames-options').hidden = !on
        $('frames-open').classList.toggle('on', on)
        placeBox()
    }
    $('frames-open').addEventListener('click', () => setFraming($('frame-box').hidden))
    $('frames-scale').addEventListener('change', placeBox)
    new ResizeObserver(placeBox).observe(canvas)
    // Dragged: inside it moves it, an edge or a corner sizes it.
    let boxDrag = null
    $('frame-box').addEventListener('pointerdown', e => {
        const h = /** @type {HTMLElement} */ (e.target).dataset?.h
        if (!h) return
        e.preventDefault()
        e.stopPropagation()
        boxDrag = {h, x: e.clientX, y: e.clientY, from: {...frameBox}}
        $('frame-box').setPointerCapture(e.pointerId)
    })
    $('frame-box').addEventListener('pointermove', e => {
        if (!boxDrag) return
        const r = canvas.getBoundingClientRect()
        const dx = (e.clientX - boxDrag.x) / r.width
        const dy = (e.clientY - boxDrag.y) / r.height
        const f = boxDrag.from
        const min = 16 / Math.min(r.width, r.height)
        let {x, y, w, h} = f
        if (boxDrag.h === 'move') {
            x = Math.max(0, Math.min(1 - w, f.x + dx))
            y = Math.max(0, Math.min(1 - h, f.y + dy))
        } else {
            if (boxDrag.h.includes('w')) {
                x = Math.max(0, Math.min(f.x + f.w - min, f.x + dx))
                w = f.x + f.w - x
            }
            if (boxDrag.h.includes('e')) w = Math.max(min, Math.min(1 - f.x, f.w + dx))
            if (boxDrag.h.includes('n')) {
                y = Math.max(0, Math.min(f.y + f.h - min, f.y + dy))
                h = f.y + f.h - y
            }
            if (boxDrag.h.includes('s')) h = Math.max(min, Math.min(1 - f.y, f.h + dy))
        }
        Object.assign(frameBox, {x, y, w, h})
        placeBox()
    })
    $('frame-box').addEventListener('pointerup', () => {
        if (!boxDrag) return
        boxDrag = null
        keepBox()
    })

    /**
     * A transparent frame of the same frame drawn over black and over
     * white: what changed between them is how much shows through. Each
     * channel's opacity is 1 - (white - black); the pixel's the most of
     * them, its colour what it adds over black. Additive light (a glow, a
     * particle's quad) is then its brightness of opacity, not a black box
     * as drawing over nothing makes it (its alpha written whole).
     *
     * @param {Uint8Array} black
     * @param {Uint8Array} white
     */
    function unblend(black, white) {
        const out = new Uint8Array(black.length)
        for (let i = 0; i < black.length; i += 4) {
            let a = 0
            for (let c = 0; c < 3; c++) a = Math.max(a, 255 - (white[i + c] - black[i + c]))
            a = Math.max(0, Math.min(255, a))
            out[i + 3] = a
            if (a === 0) continue
            for (let c = 0; c < 3; c++) out[i + c] = Math.min(255, Math.round(black[i + c] * 255 / a))
        }
        return out
    }

    /**
     * The animation's frames inside the frame (see above), each `1 / fps`
     * of a second on from its start, round the model at `angles` angles;
     * each sent to the extension: a WebP still (`webp`), or its pixels.
     * `probe`: the whole view instead, nothing sent: how much is drawn
     * in each column and row of it, all frames together (`{cols, rows}`),
     * and in each frame (`lit`). `stillAt`: the second whose frame is the
     * still (none: the first).
     */
    async function captureFrames(o) {
        const q = state.info?.sequences?.[state.info.sequence]
        if (!gl || !objects?.models.length) return {error: 'nothing drawn'}
        // Played (not a frame still): the animation baked through.
        if (!state.playing || (state.info.at !== null && state.info.at !== undefined)) {
            setPlaying(true)
            askAt()
            await new Promise(resolve => (state.whenPlayed = resolve))
        }
        const length = q ? Math.max(0, q.end - q.start) : 0
        const per = Math.max(1, Math.round(length / 1000 * o.fps) + (q && !q.looping ? 1 : 0))
        const dpr = window.devicePixelRatio || 1
        // (Under 1 a script's: a frame of so many pixels, `square`.)
        const scale = Math.max(0.01, o.scale || 1)
        // The whole view at its pixels times the scale (its shape, so the
        // frame is where it's seen), the frame's part of it read.
        const b = boxPixels()
        const W = Math.max(1, Math.round(b.vw * dpr * scale))
        const H = Math.max(1, Math.round(b.vh * dpr * scale))
        const bx = o.probe ? 0 : Math.round(b.x * dpr * scale)
        const by = o.probe ? 0 : Math.round(b.y * dpr * scale)
        const w = o.probe ? W : Math.max(1, Math.min(W - bx, Math.round(b.w * dpr * scale)))
        const h = o.probe ? H : Math.max(1, Math.min(H - by, Math.round(b.h * dpr * scale)))
        const cols = new Float64Array(w)
        const rows = new Float64Array(h)
        const lit = []
        const stillK = Math.min(per - 1, Math.round((o.stillAt ?? 0) * o.fps))
        const max = gl.getParameter(gl.MAX_RENDERBUFFER_SIZE)
        if (W > max || H > max) return {error: `${W}×${H} is past what this GPU draws (${max}): a smaller scale`}
        const samples = Math.min(4, gl.getParameter(gl.MAX_SAMPLES) || 1)
        // Drawn multisampled, resolved into a texture to read.
        const msFb = gl.createFramebuffer()
        const msColor = gl.createRenderbuffer()
        gl.bindRenderbuffer(gl.RENDERBUFFER, msColor)
        gl.renderbufferStorageMultisample(gl.RENDERBUFFER, samples, gl.RGBA8, W, H)
        const msDepth = gl.createRenderbuffer()
        gl.bindRenderbuffer(gl.RENDERBUFFER, msDepth)
        gl.renderbufferStorageMultisample(gl.RENDERBUFFER, samples, gl.DEPTH_COMPONENT24, W, H)
        gl.bindFramebuffer(gl.FRAMEBUFFER, msFb)
        gl.framebufferRenderbuffer(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.RENDERBUFFER, msColor)
        gl.framebufferRenderbuffer(gl.FRAMEBUFFER, gl.DEPTH_ATTACHMENT, gl.RENDERBUFFER, msDepth)
        const fb = gl.createFramebuffer()
        const tex = gl.createTexture()
        gl.bindTexture(gl.TEXTURE_2D, tex)
        gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, W, H, 0, gl.RGBA, gl.UNSIGNED_BYTE, null)
        gl.bindFramebuffer(gl.FRAMEBUFFER, fb)
        gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, tex, 0)
        state.capturing = true
        const yaw = state.yaw
        state.aspect = W / H
        const bg = getComputedStyle(document.body).getPropertyValue('--view-background').trim().split(',').map(Number)
        const pixels = new Uint8Array(w * h * 4)
        const still = document.createElement('canvas')
        still.width = w
        still.height = h
        const sc = /** @type {CanvasRenderingContext2D} */ (still.getContext('2d'))
        let sent = 0
        try {
            for (let a = 0; a < o.angles; a++) {
                state.yaw = yaw + a * 2 * Math.PI / o.angles
                for (let k = 0; k < per; k++) {
                    const {forward, right, up, eye: e} = basis()
                    // (Its end a millisecond before: the frame after it is the first again.)
                    const seconds = Math.min(k / o.fps, Math.max(0, length - 1) / 1000)
                    // The frame drawn over a background: its part read (GL's rows bottom up).
                    const shot = (/** @type {number[]} */ c) => {
                        gl.bindFramebuffer(gl.FRAMEBUFFER, msFb)
                        gl.viewport(0, 0, W, H)
                        gl.clearColor(c[0], c[1], c[2], 1)
                        gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT)
                        objects.once = once()
                        objects.draw(matrix(), seconds, {right, up, forward, view: forward, eye: e, light: EditorObjects.headlight({forward, right, up})}, show.gameLight && state.info?.light?.length ? light : null, light.now(performance.now() / 1000, false))
                        gl.bindFramebuffer(gl.READ_FRAMEBUFFER, msFb)
                        gl.bindFramebuffer(gl.DRAW_FRAMEBUFFER, fb)
                        gl.blitFramebuffer(0, 0, W, H, 0, 0, W, H, gl.COLOR_BUFFER_BIT, gl.NEAREST)
                        gl.bindFramebuffer(gl.FRAMEBUFFER, fb)
                        gl.readPixels(bx, H - by - h, w, h, gl.RGBA, gl.UNSIGNED_BYTE, pixels)
                        const out = new Uint8Array(w * h * 4)
                        for (let y = 0; y < h; y++) out.set(pixels.subarray((h - 1 - y) * w * 4, (h - y) * w * 4), y * w * 4)
                        return out
                    }
                    const rgba = o.transparent ? unblend(shot([0, 0, 0]), shot([1, 1, 1])) : shot([bg[0] ?? 0.1, bg[1] ?? 0.1, bg[2] ?? 0.1])
                    if (o.probe) {
                        let all = 0
                        for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
                            const a = rgba[(y * w + x) * 4 + 3]
                            if (a > 8) {
                                cols[x] += a
                                rows[y] += a
                                all += a
                            }
                        }
                        lit.push({at: seconds, all})
                        sent++
                        continue
                    }
                    // (A WebP's: one of its frames a WebP still too, the page's.)
                    let webp
                    if (o.format === 'webp' && sent === stillK) {
                        sc.putImageData(new ImageData(new Uint8ClampedArray(rgba.buffer), w, h), 0, 0)
                        const blob = await new Promise(r => still.toBlob(r, 'image/webp', o.quality ?? 1))
                        if (!blob) throw new Error('this page writes no WebP')
                        webp = new Uint8Array(await blob.arrayBuffer())
                    }
                    vscode.postMessage({type: 'framesFrame', width: w, height: h, rgba, webp})
                    sent++
                    $('frames-said').textContent = `frame ${sent} of ${per * o.angles}`
                    await new Promise(r => setTimeout(r, 0))
                }
            }
        } catch (e) {
            return {error: String(e?.message ?? e)}
        } finally {
            gl.bindFramebuffer(gl.FRAMEBUFFER, null)
            for (const f of [msFb, fb]) gl.deleteFramebuffer(f)
            gl.deleteTexture(tex)
            for (const r of [msColor, msDepth]) gl.deleteRenderbuffer(r)
            state.yaw = yaw
            state.aspect = undefined
            state.capturing = false
            state.frameScale = undefined
            state.frameMax = undefined
        }
        return o.probe ? {cols, rows, lit, width: w, height: h} : {frames: sent, width: w, height: h}
    }

    /** The animation `index` shown and played, once it's here. */
    async function showSequence(index) {
        vscode.postMessage({type: 'sequence', index})
        state.playing = true
        do await new Promise(resolve => (state.whenPlayed = resolve))
        while (state.info.sequence !== index)
    }

    /**
     * Where a probe (`captureFrames`' `probe`) says the model draws: the
     * box of its columns and rows less `trim` of what's drawn at each side
     * (a particle flown far left out), as fractions of the view; null:
     * nothing drawn.
     */
    function drawnBox({cols, rows, width, height}, trim = 0.005) {
        const span = (a, n) => {
            const all = a.reduce((x, y) => x + y, 0)
            if (!all) return null
            let lo = 0, hi = n - 1, sum = 0
            while (lo < n - 1 && sum + a[lo] <= all * trim) sum += a[lo++]
            sum = 0
            while (hi > lo && sum + a[hi] <= all * trim) sum += a[hi--]
            return [lo / n, (hi + 1) / n]
        }
        const x = span(cols, width), y = span(rows, height)
        return x && y ? {x: x[0], y: y[0], w: x[1] - x[0], h: y[1] - y[0]} : null
    }

    /**
     * The second of the animation a probe says is the one to show it by: its
     * start, unless little is there yet (a spell's effect: its particles
     * aren't out); then where the most is drawn.
     */
    function stillAt({lit}) {
        const most = lit.reduce((a, b) => (b.all > a.all ? b : a), lit[0])
        return lit[0].all >= most.all / 2 ? 0 : most.at
    }

    /** The frames' file name: the model's and the animation's. */
    const framesName = () => `${state.info?.name || 'model'}_${state.info?.sequences?.[state.info.sequence]?.name ?? ''}`.replace(/[^A-Za-z0-9_-]+/g, '_').replace(/_+$/, '')
    $('frames-go').addEventListener('click', () => vscode.postMessage({type: 'framesStart', options: framesOptions(), name: framesName()}))
    function framesOptions() {
        const q = state.info?.sequences?.[state.info.sequence]
        const seconds = q ? Math.max(0, q.end - q.start) / 1000 : 0
        let fps = Math.max(1, Math.min(60, Number($('frames-fps').value) || 15))
        if (state.frameMax && seconds * fps > state.frameMax) fps = state.frameMax / seconds
        return {format: $('frames-format').value, fps, scale: state.frameScale ?? (Number($('frames-scale').value) || 1), quality: Number($('frames-quality').value) || 1, angles: Number($('frames-angles').value), transparent: $('frames-transparent').checked, crop: false, stillAt: state.stillAt}
    }

    function draw(time) {
        requestAnimationFrame(draw)
        if (state.capturing) return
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
        // The frame exactly (the view's one): its start.
        // One played once stops at its end: Play shown, its last frame
        // held (asked for exactly), Play playing it again.
        const ended = bounds()
        // (Not while it's waited for to be drawn: a short one would be over,
        // and asked for still, before it came.)
        if (state.playing && !state.whenPlayed && once() && ended && (performance.now() - state.start) * show.speed >= ended.end - ended.start) setPlaying(false)
        const exact = !state.playing && state.info?.at !== null && state.info?.at !== undefined
        const seconds = exact ? 0 : elapsed() / 1000
        objects.animate = true
        objects.once = once()
        objects.showParticles = show.particles
        const hours = light.now(time / 1000, show.cycle)
        if (show.cycle) $('hours').value = String(hours)
        points.draw(mvp, 'grid')
        objects.draw(mvp, seconds, {right, up, forward, view: forward, eye: e, light: EditorObjects.headlight({forward, right, up})}, show.gameLight && state.info?.light?.length ? light : null, hours)
        points.draw(mvp, 'over')
        soundEvents()
        if (state.mode === 'animate' && state.playing) showFrame()
        state.drawn++
    }
    requestAnimationFrame(draw)

    /** What's shown, for the tests. */
    function say() {
        const i = state.info
        vscode.postMessage({
            type: 'rendered', game: $('game-line').hidden ? null : $('game').value, error: i?.error ?? '', name: i?.name ?? '', sequence: i?.sequence ?? -1, sequences: (i?.sequences ?? []).map(s => s.name),
            geosets: objects?.models[0]?.geosets.length ?? 0, textures: (objects?.textures ?? []).length, missing: (i?.textures ?? []).filter(t => t.error).map(t => t.path),
            playing: state.playing, team: state.team, webgl: !!gl, mode: state.mode, editing: state.mode === 'edit', tool: state.tool, picked: pickedCount(), pickedBones: [...state.pickedBones],
            vertices: [...state.mesh.values()].reduce((n, p) => n + p.length / 3, 0), bones: (i?.bones ?? []).length, frame: timeline() ? now().frame : null, said: state.said, busy: state.busy,
            frames: state.framesSaid ?? null, graphics: i?.graphics ?? '', gameModel: i?.gameModel ?? null, shownFrom: i?.shown ?? '', sounds: {played: sound.played, asked: sound.asked, decoded: [...sound.buffers.values()].filter(Boolean).length, failed: sound.failed}, layers: state.info?.layers ?? 0, show: {...show}, extras: (i?.extras ?? []).length, cameras: (i?.cameras ?? []).map(c => c.name), tileset: i?.tileset ?? '', light: (i?.light ?? []).length, labels: points.labels?.length ?? 0,
            panels: {
                materials: document.body.classList.contains('with-materials') && {cards: $('materials').querySelectorAll('.card').length, thumbs: $('materials').querySelectorAll('canvas.thumb:not(.none)').length, textures: [...$('materials').querySelectorAll('h3')].some(h => h.textContent.startsWith('Textures'))},
                textures: document.body.classList.contains('with-textures') && {count: $('textures').querySelectorAll('.texture').length, thumbs: $('textures').querySelectorAll('canvas.thumb:not(.none)').length, opened: state.openedTexture ?? null},
                sanity: document.body.classList.contains('with-sanity') && {done: !!sanity.result || !!sanity.failed, failed: sanity.failed, errors: sanity.result?.errors ?? 0, severe: sanity.result?.severe ?? 0, warnings: sanity.result?.warnings ?? 0, unused: sanity.result?.unused ?? 0, nodes: sanity.result ? sanityNodes(sanity.result) : 0},
            },
        })
    }

    /** The filter modes, as MDL names them. */
    const FILTERS = ['None', 'Transparent', 'Blend', 'Additive', 'AddAlpha', 'Modulate', 'Modulate2x']
    /** The game's replaceable textures a texture may be (0: its file). */
    const REPLACEABLE = [[0, 'File'], [1, 'Team colour'], [2, 'Team glow'], [11, 'Cliff'], [31, 'Lordaeron tree'], [32, 'Ashenvale tree'], [33, 'Barrens tree'], [34, 'Northrend tree'], [35, 'Mushroom tree'], [36, 'Ruins tree'], [37, 'Outland mushroom tree']]

    /** The operations of a change in the materials' panel, sent. */
    function change(...ops) {
        if (state.busy) return
        state.busy = true
        state.keep = true
        vscode.postMessage({type: 'edit', ops})
    }

    /** A texture's pictures, by its path (lower case, no extension): as the view draws it. */
    const pictures = new Map()
    const pictureKey = p => p.toLowerCase().replace(/\//g, '\\').replace(/\.[^.\\]*$/, '')
    /** `info.textures[i]`'s picture drawn on a canvas of its size, or null (not found, replaceable from the tileset). */
    function picture(t) {
        if (!t) return null
        const key = t.replaceableId === 1 ? 'replaceabletextures\\teamcolor\\teamcolor00' : t.replaceableId === 2 ? 'replaceabletextures\\teamglow\\teamglow00' : pictureKey(t.path)
        const p = pictures.get(key) ?? (t.replaceableId > 2 ? [...pictures.entries()].find(([k]) => k.startsWith('replaceabletextures\\') && !/team(color|glow)/.test(k))?.[1] : null)
        if (!p) return null
        if (!p.canvas) {
            const c = document.createElement('canvas')
            c.width = p.width
            c.height = p.height
            const rgba = new Uint8ClampedArray(p.rgba.buffer, p.rgba.byteOffset, p.width * p.height * 4)
            c.getContext('2d').putImageData(new ImageData(rgba, p.width, p.height), 0, 0)
            p.canvas = c
        }
        return p.canvas
    }
    /** The pictures of `root`'s `canvas[data-thumb]` (a texture's index) drawn. */
    function paintThumbs(root) {
        for (const c of root.querySelectorAll('canvas[data-thumb]')) {
            const t = state.info?.textures?.[Number(c.dataset.thumb)]
            const src = picture(t)
            const g = c.getContext('2d')
            g.clearRect(0, 0, c.width, c.height)
            // Team colour, team glow: the player's colour (as the view draws them).
            if (!src && (t?.replaceableId === 1 || t?.replaceableId === 2)) {
                const [r, gr, b] = TEAMS[state.team][1]
                if (t.replaceableId === 1) g.fillStyle = `rgb(${r},${gr},${b})`
                else {
                    const glow = g.createRadialGradient(c.width / 2, c.height / 2, 0, c.width / 2, c.height / 2, c.width / 2)
                    glow.addColorStop(0, `rgba(${r},${gr},${b},1)`)
                    glow.addColorStop(1, `rgba(${r},${gr},${b},0)`)
                    g.fillStyle = glow
                }
                g.fillRect(0, 0, c.width, c.height)
                c.classList.remove('none')
                continue
            }
            c.classList.toggle('none', !src)
            if (!src) continue
            const k = Math.min(c.width / src.width, c.height / src.height)
            const w = src.width * k
            const h = src.height * k
            g.imageSmoothingQuality = 'high'
            g.drawImage(src, (c.width - w) / 2, (c.height - h) / 2, w, h)
        }
    }
    const texName = (t, i) => `${i}: ${t.replaceableId ? (REPLACEABLE.find(r => r[0] === t.replaceableId)?.[1] ?? `replaceable ${t.replaceableId}`) : t.path.split(/[\\/]/).pop() || '(none)'}`
    const opts = (list, sel) => list.map(([v, n]) => `<option value="${v}"${v === sel ? ' selected' : ''}>${esc(n)}</option>`).join('')
    /** A panel's text inputs being typed in: not drawn again under the user. */
    const typing = root => root.contains(document.activeElement) && document.activeElement.tagName === 'INPUT' && document.activeElement.type === 'text'

    /**
     * The materials' panel (Materials): each geoset's material, each
     * material's priority plane and layers (its texture's picture, filter
     * mode, texture, alpha, unshaded, two-sided; a layer added or deleted;
     * a material copied), the texture animations. Each change is an
     * operation on the text, as the rest.
     */
    function materials() {
        const root = $('materials')
        const info = state.info
        if (!info?.materials || !document.body.classList.contains('with-materials') || typing(root)) return
        const top = root.scrollTop
        const texOptions = sel => info.textures.map((t, i) => `<option value="${i}"${i === sel ? ' selected' : ''}>${esc(texName(t, i))}</option>`).join('')
        const icon = (act, data, fa, title, disabled = false) => `<button class="icon" data-act="${act}" ${data} title="${esc(title)}"${disabled ? ' disabled' : ''}><i class="fa-solid fa-${fa}"></i></button>`
        let html = `<h3>Geosets <span class="count">${info.geosetMaterials.length}</span></h3><div class="list">`
        // Animating: shown at the frame (a key there); else all through.
        const keyed = state.mode === 'animate' && bounds()
        const at = keyed ? now().frame : null
        html += info.geosetMaterials.map((mat, g) => {
            const v = info.visibility?.[g] ?? {alpha: 1, keys: [], global: false}
            const here = keyed && v.keys.includes(at)
            const shown = `<label class="check" title="${keyed ? `Shown at frame ${at}: a key there` : 'Shown all through (where no key says)'}"><input type="checkbox" data-act="shown" data-g="${g}"${v.alpha > 0 ? ' checked' : ''}${v.global ? ' disabled' : ''}>${keyed ? `at ${at}` : 'Shown'}</label>`
            const key = here ? icon('del-shown', `data-g="${g}"`, 'key', `Its visibility's key at ${at} deleted`) : ''
            const keys = keyed && v.keys.length ? `<span class="keys" title="Its visibility's keys in the animation">keys ${v.keys.join(', ')}</span>` : ''
            return `<div class="row"><span class="label">Geoset ${g}</span><select data-act="geoset" data-g="${g}">${opts(info.materials.map((_, i) => [i, `Material ${i}`]), mat)}</select>${shown}${key}${keys}</div>`
        }).join('')
        html += `</div><h3>Materials <span class="count">${info.materials.length}</span></h3>`
        info.materials.forEach((m, mi) => {
            html += `<div class="card"><div class="card-head"><b>Material ${mi}</b><label class="dim" title="Its priority plane: drawn after those under it">Priority <input type="number" class="small" data-act="priority" data-m="${mi}" value="${m.priorityPlane}"></label><span class="spacer"></span>${icon('add-layer', `data-m="${mi}"`, 'plus', 'A layer on top: the first texture, blended')}${icon('copy', `data-m="${mi}"`, 'copy', 'A copy of it')}</div>`
            m.layers.forEach((l, li) => {
                html += `<div class="layer"><canvas class="thumb" width="40" height="40" data-thumb="${l.texture}" title="${esc(info.textures[l.texture]?.path ?? '')}"></canvas><div class="layer-body">`
                html += `<div class="row"><span class="dim">Layer ${li}${l.hd ? ' · HD' : ''}</span><select data-act="filter" data-m="${mi}" data-l="${li}" title="Its filter mode">${opts(FILTERS.map((f, i) => [i, f]), l.filterMode)}</select><span class="spacer"></span>${icon('del-layer', `data-m="${mi}" data-l="${li}"`, 'trash', 'Delete the layer', m.layers.length < 2)}</div>`
                html += `<div class="row"><select class="grow" data-act="texture" data-m="${mi}" data-l="${li}" title="Its texture">${texOptions(l.texture)}</select></div>`
                html += `<div class="row flags"><label class="dim" title="Its alpha: 0 to 1">Alpha <input type="number" class="tiny" min="0" max="1" step="0.05" data-act="alpha" data-m="${mi}" data-l="${li}" value="${l.alpha}"></label><label class="check"><input type="checkbox" data-act="unshaded" data-m="${mi}" data-l="${li}"${l.shading & 1 ? ' checked' : ''}>Unshaded</label><label class="check"><input type="checkbox" data-act="two-sided" data-m="${mi}" data-l="${li}"${l.shading & 16 ? ' checked' : ''}>Two-sided</label></div>`
                html += `<div class="row"><label class="dim" title="What its texture coordinates do (TXAN)">Texture animation <select data-act="texanim" data-m="${mi}" data-l="${li}">${opts([[-1, '(none)'], ...(info.textureAnimations ?? []).map((_, i) => [i, `Animation ${i}`])], l.textureAnimation)}</select></label></div>`
                html += '</div></div>'
            })
            html += '</div>'
        })
        // The texture animations (Retera's): each track's keys, its
        // interpolation and global sequence; a key at the frame shown.
        html += `<h3>Texture animations <span class="count">${(info.textureAnimations ?? []).length}</span></h3>`
        const b = bounds()
        const here = state.mode === 'animate' && b ? now().frame : (b?.start ?? 0)
        const TRACKS = [['translation', 'Translation', 'u, v'], ['rotation', 'Rotation', 'degrees'], ['scaling', 'Scaling', 'u, v']]
        const INTERP = ['None', 'Linear', 'Hermite', 'Bezier']
        ;(info.textureAnimations ?? []).forEach((a, ai) => {
            html += `<div class="card"><div class="card-head"><b>Animation ${ai}</b><span class="spacer"></span>${icon('ta-copy', `data-a="${ai}"`, 'copy', 'A copy of it')}${icon('ta-del', `data-a="${ai}"`, 'trash', 'Delete it (the layers with it: none)')}</div>`
            for (const [k, name, what] of TRACKS) {
                const t = a[k]
                html += `<div class="track"><div class="row">${name} <span class="dim">${what}</span>`
                if (t) html += `<select data-act="ta-interp" data-a="${ai}" data-k="${k}">${opts(INTERP.map((n, i) => [i, n]), t.interpolation)}</select><select data-act="ta-global" data-a="${ai}" data-k="${k}" title="A global sequence: looping on its own">${opts([[-1, '(the animation)'], ...(info.globalSequences ?? []).map((g, i) => [i, `Global ${i} (${g})`])], t.global)}</select>`
                html += `<span class="spacer"></span><button class="ghost" data-act="ta-key" data-a="${ai}" data-k="${k}" title="A key at frame ${here}: the value it has there"><i class="fa-solid fa-plus"></i> ${here}</button></div>`
                for (const key of t?.keys ?? []) {
                    const vals = k === 'rotation' ? [key.value] : key.value.slice(0, 2)
                    html += `<div class="row"><span class="dim frame">${key.frame}</span>${vals.map((v, i) => `<input type="number" step="${k === 'rotation' ? 5 : 0.05}"${k === 'rotation' ? ' data-angle="deg free"' : ''} data-act="ta-value" data-a="${ai}" data-k="${k}" data-f="${key.frame}" data-i="${i}" value="${Math.round(v * 1000) / 1000}">`).join('')}${icon('ta-del-key', `data-a="${ai}" data-k="${k}" data-f="${key.frame}"`, 'trash', 'Delete the key')}</div>`
                }
                html += '</div>'
            }
            html += '</div>'
        })
        html += `<div class="row"><button class="ghost" data-act="ta-add" title="A texture animation without keys"><i class="fa-solid fa-plus"></i> Texture animation</button><button class="ghost" data-act="ta-scroll" title="A new one scrolling the texture once along U through the animation shown, linear"><i class="fa-solid fa-plus"></i> Scroll</button></div>`
        root.innerHTML = html
        paintThumbs(root)
        root.scrollTop = top
    }

    /**
     * The textures' panel (Textures): each texture its picture (as the
     * view draws it), file or the game's replaceable one, wraps, the
     * materials using it; opened (the texture viewer: the file beside the
     * model or in the project, else the game's); one added.
     */
    function textures() {
        const root = $('textures')
        const info = state.info
        if (!info?.textures || !document.body.classList.contains('with-textures') || typing(root)) return
        const top = root.scrollTop
        const users = info.textures.map((_, ti) => info.materials.map((m, mi) => m.layers.some(l => l.texture === ti) ? mi : -1).filter(mi => mi >= 0))
        let html = `<h3>Textures <span class="count">${info.textures.length}</span></h3>`
        info.textures.forEach((t, ti) => {
            const name = t.replaceableId ? REPLACEABLE.find(r => r[0] === t.replaceableId)?.[1] ?? `Replaceable ${t.replaceableId}` : t.path.split(/[\\/]/).pop() || '(none)'
            const openable = !t.replaceableId ? !!t.path : t.replaceableId <= 2
            html += `<div class="card texture${t.error ? ' missing' : ''}"${t.error ? ` title="${esc(t.error)}"` : ''}><div class="tex"><canvas class="thumb big" width="64" height="64" data-thumb="${ti}"></canvas><div class="layer-body">`
            html += `<div class="row"><b class="name">${ti}: ${esc(name)}</b><span class="spacer"></span><button class="icon" data-act="open-texture" data-t="${ti}" title="Open it in the texture viewer"${openable ? '' : ' disabled'}><i class="fa-solid fa-up-right-from-square"></i></button></div>`
            if (!t.replaceableId) html += `<div class="row"><input type="text" class="grow" data-drop="texture" data-act="path" data-t="${ti}" value="${esc(t.path)}" title="The file (Enter)"></div>`
            if (t.error) html += `<div class="row error">${esc(t.error)}</div>`
            html += `<div class="row"><select data-act="replaceable" data-t="${ti}" title="Its file, or the game's replaceable texture">${opts(REPLACEABLE, t.replaceableId)}</select><label class="check"><input type="checkbox" data-act="wrap-w" data-t="${ti}"${t.flags & 1 ? ' checked' : ''}>Wrap W</label><label class="check"><input type="checkbox" data-act="wrap-h" data-t="${ti}"${t.flags & 2 ? ' checked' : ''}>Wrap H</label></div>`
            html += `<div class="row dim">${users[ti].length ? `Material ${users[ti].join(', ')}` : 'Unused'}</div>`
            html += '</div></div></div>'
        })
        html += `<div class="row"><input type="text" class="grow" data-drop="texture" id="new-texture" placeholder="Textures\\New.blp"><button class="ghost" data-act="add-texture"><i class="fa-solid fa-plus"></i> Texture</button></div>`
        root.innerHTML = html
        paintThumbs(root)
        root.scrollTop = top
    }

    /**
     * The sanity test's panel (mdx-m3-viewer's, `sanity/sanity.js`): run
     * on the model's text as it is now, again on each change while shown;
     * its counts, then each object with something to say, as a tree.
     */
    const sanity = {result: null, failed: '', asked: false}
    function askSanity() {
        if (!document.body.classList.contains('with-sanity') || sanity.asked) return
        sanity.asked = true
        vscode.postMessage({type: 'sanityModel'})
    }
    function runSanity(model) {
        sanity.asked = false
        try {
            if (!window.mdxSanity) throw new Error('the sanity test is not loaded')
            sanity.result = window.mdxSanity.test(window.mdxSanity.parse(model))
            sanity.failed = ''
        } catch (e) {
            sanity.result = null
            sanity.failed = String(e?.message ?? e)
        }
        sanityPanel()
        say()
    }
    const SANITY = [['error', 'Errors', 'circle-xmark'], ['severe', 'Severe', 'triangle-exclamation'], ['warning', 'Warnings', 'circle-exclamation'], ['unused', 'Unused', 'circle-minus']]
    function sanityPanel() {
        const root = $('sanity')
        if (!document.body.classList.contains('with-sanity')) return
        const r = sanity.result
        let html = `<h3>Sanity test <span class="spacer"></span><button class="icon" id="sanity-again" title="Again, on the text as it is now"><i class="fa-solid fa-rotate"></i></button></h3>`
        if (sanity.failed) html += `<div class="row error">${esc(sanity.failed)}</div>`
        else if (!r) html += '<div class="row dim">Testing…</div>'
        else {
            const counts = {error: r.errors, severe: r.severe, warning: r.warnings, unused: r.unused}
            html += `<div class="row sanity-counts">${SANITY.map(([k, n, fa]) => `<span class="sanity-count ${k}${counts[k] ? '' : ' zero'}" title="${n}"><i class="fa-solid fa-${fa}"></i> ${counts[k]} ${n.toLowerCase()}</span>`).join('')}</div>`
            const bad = n => n.errors || n.severe || n.warnings || n.uses === 0 || n.nodes.some(c => c.type !== 'node' || bad(c))
            const unused = n => n.nodes.reduce((k, c) => k + (c.type === 'unused' ? 1 : c.type === 'node' ? unused(c) : 0), 0)
            const icon = Object.fromEntries(SANITY.map(([k, , fa]) => [k, fa]))
            const tree = (n, depth) => n.nodes.map(c => {
                if (c.type !== 'node') return `<div class="issue ${c.type}"><i class="fa-solid fa-${icon[c.type] ?? 'circle-info'}"></i><span>${esc(c.message)}</span></div>`
                if (!bad(c)) return ''
                const sum = [c.errors && `${c.errors} error${c.errors > 1 ? 's' : ''}`, c.severe && `${c.severe} severe`, c.warnings && `${c.warnings} warning${c.warnings > 1 ? 's' : ''}`, c.uses === 0 && 'unused', unused(c) && `${unused(c)} unused`].filter(Boolean).join(', ')
                const cls = c.errors ? 'error' : c.severe ? 'severe' : c.warnings ? 'warning' : 'unused'
                return `<details class="node"${depth < 1 && (c.errors || c.severe) ? ' open' : ''}><summary><span class="mark ${cls}"></span>${esc(c.name)} <span class="dim">${sum}</span></summary>${tree(c, depth + 1)}</details>`
            }).join('')
            const body = tree(r, 0)
            html += body || '<div class="row dim">Nothing to say: the model is sane.</div>'
        }
        root.innerHTML = html
        $('sanity-again')?.addEventListener('click', () => {
            sanity.asked = false
            askSanity()
        })
    }
    const sanityNodes = n => n.nodes.reduce((k, c) => k + (c.type === 'node' ? 1 + sanityNodes(c) : 0), 0)

    const onMaterials = e => {
        const el = e.target.closest('[data-act]')
        if (!el) return
        const {act} = el.dataset
        const m = Number(el.dataset.m)
        const l = Number(el.dataset.l)
        const t = Number(el.dataset.t)
        if (e.type === 'click' && el.tagName === 'BUTTON') {
            if (act === 'copy') change({op: 'add_material', like: m})
            else if (act === 'add-layer') change({op: 'add_layer', material: m, texture: 0, filter_mode: 2})
            else if (act === 'del-layer') change({op: 'delete_layer', material: m, layer: l})
            else if (act === 'del-shown') change({op: 'delete_geoset_alpha_key', geoset: Number(el.dataset.g), frame: now().frame})
            else if (act === 'ta-add') change({op: 'add_texture_animation'})
            else if (act === 'ta-copy') change({op: 'add_texture_animation', like: Number(el.dataset.a)})
            else if (act === 'ta-del') change({op: 'delete_texture_animation', index: Number(el.dataset.a)})
            else if (act === 'ta-del-key') change({op: 'delete_texture_animation_key', index: Number(el.dataset.a), track: el.dataset.k, frame: Number(el.dataset.f)})
            else if (act === 'ta-scroll') {
                const b = bounds() ?? {start: 0, end: 1000}
                const index = state.info.textureAnimations?.length ?? 0
                change({op: 'add_texture_animation'},
                    {op: 'set_texture_animation_key', index, track: 'translation', frame: b.start, value: [0, 0, 0]},
                    {op: 'set_texture_animation_key', index, track: 'translation', frame: b.end, value: [1, 0, 0]})
            } else if (act === 'ta-key') {
                // The value the track has at the frame: the key's before it, else the rest's.
                const a = Number(el.dataset.a)
                const k = el.dataset.k
                const b = bounds()
                const frame = state.mode === 'animate' && b ? now().frame : (b?.start ?? 0)
                const keys = state.info.textureAnimations[a][k]?.keys ?? []
                const before = [...keys].reverse().find(x => x.frame <= frame) ?? keys[0]
                if (k === 'rotation') change({op: 'set_texture_animation_key', index: a, track: k, frame, angle: before?.value ?? 0})
                else change({op: 'set_texture_animation_key', index: a, track: k, frame, value: before?.value ?? (k === 'scaling' ? [1, 1, 1] : [0, 0, 0])})
            }
            else if (act === 'open-texture') {
                const tex = state.info.textures[t]
                const name = tex.replaceableId === 1 ? 'ReplaceableTextures\\TeamColor\\TeamColor00.blp' : tex.replaceableId === 2 ? 'ReplaceableTextures\\TeamGlow\\TeamGlow00.blp' : tex.path
                state.openedTexture = name
                vscode.postMessage({type: 'openTexture', name})
                say()
            }
            else if (act === 'add-texture') {
                const path = $('new-texture').value.trim()
                if (path) change({op: 'add_texture', path})
            }
            return
        }
        if (e.type !== 'change') return
        if (act === 'shown') {
            const keyed = state.mode === 'animate' && bounds()
            change({op: 'set_geoset_alpha', geoset: Number(el.dataset.g), alpha: el.checked ? 1 : 0, ...(keyed ? {frame: now().frame} : {})})
        } else if (act === 'geoset') change({op: 'set_geoset_material', geoset: Number(el.dataset.g), material: Number(el.value)})
        else if (act === 'priority') change({op: 'set_material', index: m, priority_plane: Math.round(Number(el.value))})
        else if (act === 'filter') change({op: 'set_layer', material: m, layer: l, filter_mode: Number(el.value)})
        else if (act === 'texture') change({op: 'set_layer', material: m, layer: l, texture: Number(el.value)})
        else if (act === 'alpha') change({op: 'set_layer', material: m, layer: l, alpha: Math.max(0, Math.min(1, Number(el.value)))})
        else if (act === 'unshaded') change({op: 'set_layer', material: m, layer: l, unshaded: el.checked})
        else if (act === 'texanim') change({op: 'set_layer', material: m, layer: l, texture_animation: Number(el.value)})
        else if (act === 'ta-interp') change({op: 'set_texture_animation_track', index: Number(el.dataset.a), track: el.dataset.k, interpolation: Number(el.value)})
        else if (act === 'ta-global') change({op: 'set_texture_animation_track', index: Number(el.dataset.a), track: el.dataset.k, global_sequence: Number(el.value)})
        else if (act === 'ta-value') {
            const a = Number(el.dataset.a)
            const k = el.dataset.k
            const frame = Number(el.dataset.f)
            const key = state.info.textureAnimations[a][k].keys.find(x => x.frame === frame)
            if (k === 'rotation') change({op: 'set_texture_animation_key', index: a, track: k, frame, angle: Number(el.value)})
            else {
                const value = key.value.slice()
                value[Number(el.dataset.i)] = Number(el.value)
                change({op: 'set_texture_animation_key', index: a, track: k, frame, value})
            }
        }
        else if (act === 'two-sided') change({op: 'set_layer', material: m, layer: l, two_sided: el.checked})
        else if (act === 'replaceable') change({op: 'set_texture', index: t, replaceable_id: Number(el.value), ...(Number(el.value) ? {path: ''} : {})})
        else if (act === 'wrap-w') change({op: 'set_texture', index: t, wrap_width: el.checked})
        else if (act === 'wrap-h') change({op: 'set_texture', index: t, wrap_height: el.checked})
        else if (act === 'path') change({op: 'set_texture', index: t, path: el.value.trim()})
    }
    /**
     * The particle emitters' panel (Particles, Retera's particle editor):
     * each emitter's fields (a field a track animates marked: its keys
     * stand), its colours as colours; a new one under a bone, at its
     * pivot, or a copy of one. Each change an operation on the text.
     */
    const EMITTER_FILTERS = ['Blend', 'Additive', 'Modulate', 'Modulate2x', 'AlphaKey']
    /** The attachment points' names the game knows (each with " Ref"). */
    const ATTACH_NAMES = ['Origin', 'Overhead', 'Head', 'Chest', 'Hand Left', 'Hand Right', 'Foot Left', 'Foot Right', 'Weapon', 'Weapon Left', 'Weapon Right', 'Sprite First', 'Sprite Second', 'Sprite Third', 'Sprite Fourth', 'Sprite Fifth', 'Sprite Sixth', 'Medium', 'Large', 'Mount', 'Rear', 'Left', 'Right']
    const hex = c => '#' + c.map(v => Math.round(Math.max(0, Math.min(1, v)) * 255).toString(16).padStart(2, '0')).join('')
    const rgb = h => [1, 3, 5].map(i => parseInt(h.slice(i, i + 2), 16) / 255)
    function particles() {
        const root = $('particles')
        const info = state.info
        if (!info?.emitters || root.hidden) return
        // (Ribbons and particle emitters alike.)
        if (root.contains(document.activeElement) && document.activeElement.tagName === 'INPUT' && document.activeElement.type !== 'checkbox') return
        const top = root.scrollTop
        const num = (e, k, step = 1, title = '', angle = '') => `<label title="${esc(title)}">${k.replace(/_/g, ' ')}${e.keyed.includes(k) ? ' <i class="fa-solid fa-key" title="A track keys it: its keys stand"></i>' : ''} <input type="number" step="${step}"${angle && ` data-angle="${angle}"`} data-e="${esc(e.name)}" data-k="${k}" value="${e[k]}"></label>`
        const three = (e, k, step) => `<label>${k} ${e[k].map((v, i) => `<input type="number" step="${step}" data-e="${esc(e.name)}" data-k="${k}" data-i="${i}" value="${v}" class="small">`).join('')}</label>`
        const flag = (e, k, label) => `<label><input type="checkbox" data-e="${esc(e.name)}" data-k="${k}"${e[k] ? ' checked' : ''}>${label}</label>`
        const texOpts = sel => info.textures.map((t, i) => `<option value="${i}"${i === sel ? ' selected' : ''}>${i}: ${esc(t.replaceableId ? `replaceable ${t.replaceableId}` : t.path.split(/[\\/]/).pop())}</option>`).join('')
        let html = `<h3>Particle emitters (${info.emitters.length})</h3>`
        for (const e of info.emitters) {
            html += `<details class="emitter" data-name="${esc(e.name)}"${state.openEmitters?.has(e.name) ? ' open' : ''}><summary><b>${esc(e.name)}</b>${e.parent ? ` <span class="dim">under ${esc(e.parent)}</span>` : ''}</summary>
<div class="row">${num(e, 'emission_rate', 1, 'Particles a second')}${num(e, 'life_span', 0.1, 'Seconds')}</div>
<div class="row">${num(e, 'speed')}${num(e, 'variation', 0.05)}${num(e, 'latitude', 1, 'Degrees from straight up', 'deg half')}${num(e, 'gravity')}</div>
<div class="row">${num(e, 'width')}${num(e, 'length')}${num(e, 'time_middle', 0.05, "The middle of a particle's life, 0 to 1")}${num(e, 'tail_length', 0.1)}</div>
<div class="row"><label>filter <select data-e="${esc(e.name)}" data-k="filter_mode">${EMITTER_FILTERS.map((f, i) => `<option value="${i}"${i === e.filter_mode ? ' selected' : ''}>${f}</option>`).join('')}</select></label>
<label>shows <select data-e="${esc(e.name)}" data-k="head_or_tail">${['Head', 'Tail', 'Both'].map((f, i) => `<option value="${i}"${i === e.head_or_tail ? ' selected' : ''}>${f}</option>`).join('')}</select></label></div>
<div class="row"><label>texture <select data-e="${esc(e.name)}" data-k="texture">${texOpts(e.texture)}</select></label>${num(e, 'rows')}${num(e, 'columns')}</div>
<div class="row">colours ${e.colors.map((c, i) => `<input type="color" data-e="${esc(e.name)}" data-k="colors" data-i="${i}" value="${hex(c)}">`).join('')}</div>
<div class="row">${three(e, 'alphas', 1)}</div><div class="row">${three(e, 'scaling', 1)}</div>
<div class="row">${three(e, 'head_intervals', 1)}</div><div class="row">${three(e, 'tail_intervals', 1)}</div>
<div class="row">${flag(e, 'unshaded', 'Unshaded')}${flag(e, 'unfogged', 'Unfogged')}${flag(e, 'squirt', 'Squirt')}${flag(e, 'line_emitter', 'Line')}${flag(e, 'model_space', 'Model space')}${flag(e, 'xy_quad', 'XY quad')}${flag(e, 'sort_far_z', 'Sort far Z')}</div>
<div class="row"><button data-copy="${esc(e.name)}" title="Another as it, at the same place">Copy</button> <button data-del-node="${esc(e.name)}" title="Delete it (the nodes after it renumbered)"><i class="fa-solid fa-trash"></i></button></div></details>`
        }
        const bones = (info.bones ?? []).map(b => `<option value="${esc(b.name)}">${esc(b.name)}</option>`).join('')
        html += `<h3>New</h3><div class="row"><input type="text" id="emitter-name" placeholder="Name"> under <select id="emitter-parent"><option value="">(at the top)</option>${bones}</select> <button id="emitter-add">+ Emitter</button><button id="ribbon-add">+ Ribbon</button></div>`
        // The ribbon emitters (Retera's): each its fields, its colour.
        const rnum = (r, k, step = 1, title = '') => `<label title="${esc(title)}">${k.replace(/_/g, ' ')}${r.keyed.includes(k) ? ' <i class="fa-solid fa-key" title="A track keys it: its keys stand"></i>' : ''} <input type="number" step="${step}" data-r="${esc(r.name)}" data-k="${k}" value="${r[k]}"></label>`
        html += `<h3>Ribbon emitters (${(info.ribbons ?? []).length})</h3>`
        for (const r of info.ribbons ?? []) {
            html += `<details class="emitter" data-name="${esc(r.name)}"${state.openEmitters?.has(r.name) ? ' open' : ''}><summary><b>${esc(r.name)}</b>${r.parent ? ` <span class="dim">under ${esc(r.parent)}</span>` : ''}</summary>
<div class="row">${rnum(r, 'height_above')}${rnum(r, 'height_below')}${rnum(r, 'gravity')}</div>
<div class="row">${rnum(r, 'emission_rate', 1, 'Segments a second')}${rnum(r, 'life_span', 0.1, 'Seconds')}${rnum(r, 'alpha', 0.05)}</div>
<div class="row"><label>colour${r.keyed.includes('color') ? ' <i class="fa-solid fa-key"></i>' : ''} <input type="color" data-r="${esc(r.name)}" data-k="color" value="${hex(r.color)}"></label>
<label>material <select data-r="${esc(r.name)}" data-k="material">${info.materials.map((_, i) => `<option value="${i}"${i === r.material ? ' selected' : ''}>Material ${i}</option>`).join('')}</select></label></div>
<div class="row">${rnum(r, 'rows')}${rnum(r, 'columns')}${rnum(r, 'texture_slot', 1, 'The cell of the texture shown')}</div>
<div class="row"><button data-copy-ribbon="${esc(r.name)}" title="Another as it, at the same place">Copy</button> <button data-del-node="${esc(r.name)}" title="Delete it (the nodes after it renumbered)"><i class="fa-solid fa-trash"></i></button></div></details>`
        }
        // The lights (Retera's): each its kind, attenuation, colours and
        // intensities; Reforged's shadows and falloff by the version.
        const lnum = (l, k, step = 1, title = '') => `<label title="${esc(title)}">${k.replace(/_/g, ' ')}${l.keyed.includes(k) ? ' <i class="fa-solid fa-key" title="A track keys it: its keys stand"></i>' : ''} <input type="number" step="${step}" data-li="${esc(l.name)}" data-k="${k}" value="${l[k]}"></label>`
        const lcolor = (l, k) => `<label>${k.replace(/_/g, ' ')}${l.keyed.includes(k) ? ' <i class="fa-solid fa-key"></i>' : ''} <input type="color" data-li="${esc(l.name)}" data-k="${k}" value="${hex(l[k])}"></label>`
        html += `<h3>Lights (${(info.lights ?? []).length})</h3>`
        for (const l of info.lights ?? []) {
            html += `<details class="emitter" data-name="${esc(l.name)}"${state.openEmitters?.has(l.name) ? ' open' : ''}><summary><b>${esc(l.name)}</b> <span class="dim">${['Omnidirectional', 'Directional', 'Ambient'][l.kind] ?? l.kind}${l.parent ? `, under ${esc(l.parent)}` : ''}</span></summary>
<div class="row"><label>kind <select data-li="${esc(l.name)}" data-k="kind">${['Omnidirectional', 'Directional', 'Ambient'].map((n, i) => `<option value="${i}"${i === l.kind ? ' selected' : ''}>${n}</option>`).join('')}</select></label></div>
<div class="row">${lnum(l, 'attenuation_start')}${lnum(l, 'attenuation_end')}</div>
<div class="row">${lcolor(l, 'color')}${lnum(l, 'intensity', 0.1)}</div>
<div class="row">${lcolor(l, 'ambient_color')}${lnum(l, 'ambient_intensity', 0.1)}</div>
${info.version >= 1300 ? `<div class="row"><label><input type="checkbox" data-li="${esc(l.name)}" data-k="shadows"${l.shadows ? ' checked' : ''}>Casts shadows</label>${lnum(l, 'shadow_start')}${lnum(l, 'shadow_end')}</div>` : ''}
${info.version >= 1200 ? `<div class="row">${lnum(l, 'shadow_intensity', 0.1)}</div>` : ''}
${info.version >= 1600 ? `<div class="row">falloff ${l.falloff.map((v, i) => `<input type="number" step="0.01" data-li="${esc(l.name)}" data-k="falloff" data-i="${i}" value="${v}" class="small">`).join('')}</div>` : ''}
<div class="row"><button data-copy-light="${esc(l.name)}" title="Another as it, at the same place">Copy</button> <button data-del-node="${esc(l.name)}" title="Delete it (the nodes after it renumbered)"><i class="fa-solid fa-trash"></i></button></div></details>`
        }
        html += `<div class="row"><button id="light-add" title="A white omnidirectional light, under the bone picked above">+ Light</button></div>`
        // The attachment points (Retera's): each its name (where things
        // attach), parent, pivot, the model on it.
        const atch = (info.extras ?? []).filter(e => e.kind === 'attachment')
        const parents = sel => `<option value=""${sel ? '' : ' selected'}>(at the top)</option>` + (info.bones ?? []).map(b => `<option value="${esc(b.name)}"${b.name === sel ? ' selected' : ''}>${esc(b.name)}</option>`).join('')
        html += `<h3>Attachment points (${atch.length})</h3><datalist id="attach-names">${ATTACH_NAMES.map(n => `<option value="${n} Ref">`).join('')}</datalist>`
        for (const a of atch) {
            html += `<details class="emitter" data-name="${esc(a.name)}"${state.openEmitters?.has(a.name) ? ' open' : ''}><summary><b>${esc(a.name)}</b>${a.parent ? ` <span class="dim">under ${esc(a.parent)}</span>` : ''}</summary>
<div class="row"><label>name <input type="text" list="attach-names" data-at="${esc(a.name)}" data-k="rename" value="${esc(a.name)}" title="Where things attach (Enter)"></label></div>
<div class="row"><label>under <select data-at="${esc(a.name)}" data-k="parent">${parents(a.parent)}</select></label></div>
<div class="row">pivot ${a.pivot.map((v, i) => `<input type="number" step="1" data-at="${esc(a.name)}" data-k="pivot" data-i="${i}" value="${Math.round(v * 1000) / 1000}" class="small">`).join('')}</div>
<div class="row"><label>model <input type="text" data-drop="model" data-at="${esc(a.name)}" data-k="path" value="${esc(a.path)}" placeholder="(none)" title="A model on it (Enter)"></label></div>
<div class="row"><button data-del-node="${esc(a.name)}" title="Delete it (the nodes after it renumbered)"><i class="fa-solid fa-trash"></i></button></div></details>`
        }
        html += `<div class="row"><input type="text" id="attach-name" list="attach-names" placeholder="Origin Ref"> <button id="attach-add" title="An attachment point under the bone picked above, at its pivot">+ Attachment</button></div>`
        // The cameras (Retera's; the portrait's): each its place, target,
        // field of view, near and far; taken from the view, looked through.
        const cams = info.cameras ?? []
        const deg = r => Math.round(r * 180 / Math.PI * 100) / 100
        html += `<h3>Cameras (${cams.length})</h3>`
        cams.forEach((c, ci) => {
            const v3 = k => c[k].map((x, i) => `<input type="number" step="1" data-cam="${esc(c.name)}" data-k="${k}" data-i="${i}" value="${Math.round(x * 1000) / 1000}" class="small">`).join('')
            html += `<details class="emitter" data-name="cam:${esc(c.name)}"${state.openEmitters?.has('cam:' + c.name) ? ' open' : ''}><summary><b>${esc(c.name)}</b>${show.camera === ci ? ' <span class="dim">(looked through)</span>' : ''}</summary>
<div class="row"><label>name <input type="text" data-cam="${esc(c.name)}" data-k="rename" value="${esc(c.name)}" title="(Enter)"></label></div>
<div class="row">position ${v3('position')}</div><div class="row">target ${v3('target')}</div>
<div class="row"><label>field of view <input type="number" step="1" data-cam="${esc(c.name)}" data-k="fov" data-angle="deg half" value="${deg(c.fov)}"></label></div>
<div class="row"><label>near <input type="number" step="1" data-cam="${esc(c.name)}" data-k="near" value="${c.near}"></label><label>far <input type="number" step="10" data-cam="${esc(c.name)}" data-k="far" value="${c.far}"></label></div>
<div class="row"><button data-cam-look="${ci}" title="See through it (the view's camera menu)">Look through</button> <button data-cam-take="${esc(c.name)}" title="Its position and target the view's now">From the view</button> <button data-cam-copy="${esc(c.name)}">Copy</button> <button data-cam-del="${esc(c.name)}" title="Delete it"><i class="fa-solid fa-trash"></i></button></div></details>`
        })
        html += `<div class="row"><input type="text" id="camera-name" placeholder="Portrait"> <button id="camera-add" title="A camera where the view is now, looking where it looks">+ Camera</button></div>`
        root.innerHTML = html
        root.scrollTop = top
    }
    const onParticles = e => {
        const el = e.target
        // A camera's field.
        if (el.dataset.cam && e.type === 'change') {
            const k = el.dataset.k
            const c = state.info.cameras.find(x => x.name === el.dataset.cam)
            if (k === 'position' || k === 'target') {
                const v = c[k].slice()
                v[Number(el.dataset.i)] = Number(el.value)
                change({op: 'set_camera', name: c.name, [k]: v})
            } else if (k === 'fov') change({op: 'set_camera', name: c.name, field_of_view: Number(el.value) * Math.PI / 180})
            else if (k === 'rename') {
                if (el.value.trim() && el.value.trim() !== c.name) change({op: 'set_camera', name: c.name, rename: el.value.trim()})
            } else change({op: 'set_camera', name: c.name, [k]: Number(el.value)})
            return
        }
        // An attachment point's field.
        if (el.dataset.at && e.type === 'change') {
            const k = el.dataset.k
            const a = state.info.extras.find(x => x.kind === 'attachment' && x.name === el.dataset.at)
            if (k === 'pivot') {
                const pivot = a.pivot.slice()
                pivot[Number(el.dataset.i)] = Number(el.value)
                change({op: 'set_attachment', name: a.name, pivot})
            } else if (k === 'parent') change({op: 'set_attachment', name: a.name, parent: el.value || null})
            else if (k === 'rename') {
                if (el.value.trim() && el.value.trim() !== a.name) change({op: 'set_attachment', name: a.name, rename: el.value.trim()})
            } else change({op: 'set_attachment', name: a.name, path: el.value.trim()})
            return
        }
        // A light's field.
        if (el.dataset.li && e.type === 'change') {
            const k = el.dataset.k
            const light = state.info.lights.find(x => x.name === el.dataset.li)
            let value
            if (el.type === 'checkbox') value = el.checked
            else if (el.type === 'color') value = rgb(el.value)
            else if (k === 'falloff') {
                value = light.falloff.slice()
                value[Number(el.dataset.i)] = Number(el.value)
            } else value = Number(el.value)
            change({op: 'set_light', name: el.dataset.li, [k]: value})
            return
        }
        // A ribbon's field.
        if (el.dataset.r && e.type === 'change') {
            const k = el.dataset.k
            change({op: 'set_ribbon', name: el.dataset.r, [k]: k === 'color' ? rgb(el.value) : Number(el.value)})
            return
        }
        const name = el.dataset.e
        if (e.type === 'toggle' || !name) return
        const k = el.dataset.k
        const emitter = state.info.emitters.find(x => x.name === name)
        let value
        if (el.type === 'checkbox') value = el.checked
        else if (k === 'colors') {
            value = emitter.colors.map(c => c.slice())
            value[Number(el.dataset.i)] = rgb(el.value)
        } else if (el.dataset.i !== undefined) {
            value = emitter[k].slice()
            value[Number(el.dataset.i)] = Number(el.value)
        } else value = Number(el.value)
        change({op: 'set_emitter', name, [k]: value})
    }
    $('particles').addEventListener('change', onParticles)
    $('particles').addEventListener('toggle', e => {
        const d = e.target.closest?.('details')
        if (!d) return
        state.openEmitters ??= new Set()
        if (d.open) state.openEmitters.add(d.dataset.name)
        else state.openEmitters.delete(d.dataset.name)
    }, true)
    $('particles').addEventListener('click', e => {
        const copy = e.target.closest('[data-copy]')?.dataset.copy
        if (copy) {
            const src = state.info.emitters.find(x => x.name === copy)
            let n = 2
            while (state.info.emitters.some(x => x.name === `${copy}${n}`)) n++
            change({op: 'add_emitter', name: `${copy}${n}`, like: copy, parent: src.parent, pivot: src.pivot})
        } else if (e.target.closest('[data-copy-ribbon]')) {
            const from = e.target.closest('[data-copy-ribbon]').dataset.copyRibbon
            const src = state.info.ribbons.find(x => x.name === from)
            let n = 2
            while (state.info.ribbons.some(x => x.name === `${from}${n}`)) n++
            change({op: 'add_ribbon', name: `${from}${n}`, like: from, parent: src.parent, pivot: src.pivot})
        } else if (e.target.closest('[data-copy-light]')) {
            const from = e.target.closest('[data-copy-light]').dataset.copyLight
            const src = state.info.lights.find(x => x.name === from)
            let n = 2
            while (state.info.lights.some(x => x.name === `${from}${n}`)) n++
            change({op: 'add_light', name: `${from}${n}`, like: from, parent: src.parent, pivot: src.pivot})
        } else if (e.target.closest('[data-del-node]')) {
            change({op: 'delete_node', name: e.target.closest('[data-del-node]').dataset.delNode})
        } else if (e.target.closest('[data-cam-look]')) {
            show.camera = Number(e.target.closest('[data-cam-look]').dataset.camLook)
            $('camera').value = String(show.camera)
            say()
            particles()
        } else if (e.target.closest('[data-cam-take]')) {
            const name = e.target.closest('[data-cam-take]').dataset.camTake
            change({op: 'set_camera', name, position: eye(), target: [...state.target]})
        } else if (e.target.closest('[data-cam-copy]')) {
            const from = e.target.closest('[data-cam-copy]').dataset.camCopy
            let n = 2
            while (state.info.cameras.some(x => x.name === `${from}${n}`)) n++
            change({op: 'add_camera', name: `${from}${n}`, like: from})
        } else if (e.target.closest('[data-cam-del]')) {
            const name = e.target.closest('[data-cam-del]').dataset.camDel
            if (state.info.cameras[show.camera]?.name === name) show.camera = -1
            change({op: 'delete_camera', name})
        } else if (e.target.id === 'camera-add') {
            const name = $('camera-name').value.trim() || 'Portrait'
            change({op: 'add_camera', name, position: eye(), target: [...state.target], field_of_view: 60 * Math.PI / 180, near: Math.max(state.distance / 1000, 1), far: state.distance * 20 + 1000})
        } else if (e.target.id === 'attach-add') {
            const name = $('attach-name').value.trim() || 'Origin Ref'
            const parent = $('emitter-parent').value || null
            const pivot = (state.info.bones ?? []).find(b => b.name === parent)?.pivot ?? [...state.target]
            change({op: 'add_attachment', name, parent, pivot})
        } else if (e.target.id === 'light-add') {
            const name = $('emitter-name').value.trim() || 'Light'
            const parent = $('emitter-parent').value || null
            const pivot = (state.info.bones ?? []).find(b => b.name === parent)?.pivot ?? [...state.target]
            change({op: 'add_light', name, parent, pivot})
        } else if (e.target.id === 'ribbon-add') {
            const name = $('emitter-name').value.trim() || 'Ribbon'
            const parent = $('emitter-parent').value || null
            const pivot = (state.info.bones ?? []).find(b => b.name === parent)?.pivot ?? [...state.target]
            change({op: 'add_ribbon', name, parent, pivot})
        } else if (e.target.id === 'emitter-add') {
            const name = $('emitter-name').value.trim() || 'Emitter'
            const parent = $('emitter-parent').value || null
            const pivot = (state.info.bones ?? []).find(b => b.name === parent)?.pivot ?? [...state.target]
            change({op: 'add_emitter', name, parent, pivot})
        }
    })
    /**
     * The animations' panel (Animations, Retera's): each animation's name,
     * frames, looping, move speed, rarity; one copied (every key of its
     * frames with it) or added empty, one deleted. Each an operation on
     * the text.
     */
    function sequencesPanel() {
        const root = $('sequences')
        const info = state.info
        if (!info?.sequences || root.hidden) return
        if (root.contains(document.activeElement) && document.activeElement.tagName === 'INPUT' && document.activeElement.type !== 'checkbox') return
        const top = root.scrollTop
        let html = `<h3>Animations (${info.sequences.length})</h3><div class="row"><button id="sequences-measure" title="Every animation's extents measured from its frames (the vertices moved by their bones; the geosets shown), the model's too">Measure all extents</button></div>`
        info.sequences.forEach((q, i) => {
            const at = (k, step = 1) => `<input type="number" step="${step}" data-q="${i}" data-k="${k}" value="${q[k]}">`
            html += `<div class="emitter${i === info.sequence ? ' current' : ''}"><div class="row"><input type="text" data-q="${i}" data-k="name" value="${esc(q.name)}" title="Its name (Enter)"> ${i === info.sequence ? '<span class="dim">(shown)</span>' : `<button data-q-show="${i}">Show</button>`}</div>
<div class="row"><label>from ${at('start')}</label><label>to ${at('end')}</label></div>
<div class="row"><label><input type="checkbox" data-q="${i}" data-k="looping"${q.looping ? ' checked' : ''}>Looping</label><label>move speed ${at('moveSpeed')}</label><label>rarity ${at('rarity')}</label></div>
<div class="row"><span class="dim" title="Its extent's radius">radius ${Math.round(q.radius * 10) / 10}</span> <button data-q-measure="${i}" title="Its extents measured from its frames">Measure</button> <button data-q-copy="${i}" title="A copy after the last: every key of its frames with it">Copy</button> <button data-q-del="${i}" title="Delete it (its keys stay in the frames)"><i class="fa-solid fa-trash"></i></button></div></div>`
        })
        html += `<h3>New</h3><div class="row"><input type="text" id="sequence-name" placeholder="Stand - 2"> <label>frames <input type="number" id="sequence-length" value="1000" step="100"></label> <button id="sequence-add" title="An empty animation after the last">+ Animation</button></div>`
        root.innerHTML = html
        root.scrollTop = top
    }
    $('sequences').addEventListener('change', e => {
        const el = e.target
        if (el.dataset.q === undefined) return
        const index = Number(el.dataset.q)
        const k = el.dataset.k
        if (k === 'name') {
            if (el.value.trim()) change({op: 'set_sequence', index, name: el.value.trim()})
        } else if (k === 'looping') change({op: 'set_sequence', index, looping: el.checked})
        else if (k === 'moveSpeed') change({op: 'set_sequence', index, move_speed: Number(el.value)})
        else change({op: 'set_sequence', index, [k]: Math.max(0, Math.round(Number(el.value)))})
    })
    $('sequences').addEventListener('click', e => {
        const t = e.target.closest('button')
        if (!t) return
        if (t.dataset.qShow !== undefined) {
            $('sequence').value = t.dataset.qShow
            vscode.postMessage({type: 'sequence', index: Number(t.dataset.qShow)})
        } else if (t.dataset.qCopy !== undefined) {
            const i = Number(t.dataset.qCopy)
            const base = state.info.sequences[i].name.replace(/\s*-\s*\d+$/, '')
            let n = 2
            while (state.info.sequences.some(q => q.name === `${base} - ${n}`)) n++
            change({op: 'add_sequence', name: `${base} - ${n}`, copy_of: i})
        } else if (t.dataset.qDel !== undefined) change({op: 'delete_sequence', index: Number(t.dataset.qDel)})
        else if (t.dataset.qMeasure !== undefined) change({op: 'measure_extents', sequence: Number(t.dataset.qMeasure)})
        else if (t.id === 'sequences-measure') change({op: 'measure_extents'})
        else if (t.id === 'sequence-add') {
            const name = $('sequence-name').value.trim() || 'Stand'
            change({op: 'add_sequence', name, length: Math.max(1, Math.round(Number($('sequence-length').value) || 1000))})
        }
    })
    $('sequences-open').addEventListener('click', () => {
        $('sequences').hidden = !$('sequences').hidden
        $('sequences-open').classList.toggle('on', !$('sequences').hidden)
        sequencesPanel()
    })
    $('particles-open').addEventListener('click', () => {
        $('particles').hidden = !$('particles').hidden
        document.body.classList.toggle('with-particles', !$('particles').hidden)
        $('particles-open').classList.toggle('on', !$('particles').hidden)
        particles()
    })

    for (const id of ['materials', 'textures']) {
        $(id).addEventListener('click', onMaterials)
        $(id).addEventListener('change', onMaterials)
    }
    /** A side panel (materials, textures, sanity) shown or not. */
    function sidePanel(name, on) {
        document.body.classList.toggle(`with-${name}`, on)
        $(`${name}-open`).classList.toggle('on', on)
        if (name === 'materials') materials()
        else if (name === 'textures') textures()
        else {
            sanity.result = null
            sanity.failed = ''
            sanityPanel()
            askSanity()
        }
    }
    for (const name of ['materials', 'textures', 'sanity']) $(`${name}-open`).addEventListener('click', () => sidePanel(name, !document.body.classList.contains(`with-${name}`)))


    window.addEventListener('message', async ({data}) => {
        // For the tests: the camera turned as a drag would; what the
        // mouse and the panel do.
        if (data.type === 'turn') {
            state.yaw = data.yaw ?? state.yaw
            state.pitch = data.pitch ?? state.pitch
            return
        }
        if (data.type === 'test') {
            // (A script's frames of a model not here yet: framed by nothing,
            // it would come before they're taken and be seen so.)
            if (data.frames && data.square && !objects?.models.length) {
                vscode.postMessage({type: 'framesEnd', error: 'nothing drawn'})
                return
            }
            if (data.click) $(data.click).click()
            if (data.choose) {
                $(data.choose).value = data.value
                $(data.choose).dispatchEvent(new Event('change'))
            }
            if (data.editing !== undefined) setMode(data.editing ? 'edit' : 'view')
            if (data.mode !== undefined) setMode(data.mode)
            if (data.pickBones !== undefined) setPickBones(data.pickBones)
            if (data.frame !== undefined) setFrame(data.frame)
            if (data.pickAll) pickAll()
            for (const init of data.wheel ?? []) canvas.dispatchEvent(new WheelEvent('wheel', {bubbles: true, cancelable: true, ...init}))
            if (data.box) pickBox(...data.box, data.how ?? 'set')
            if (data.boneNames) {
                state.pickedBones = new Set(data.boneNames)
                showPicked()
            }
            if (data.drag) {
                const t = transformOf(data.drag)
                if (t) run('transform', t)
            }
            if (data.show) {
                Object.assign(show, data.show)
                if (data.show.speed) setSpeed(data.show.speed)
                for (const key of ['grid', 'particles', 'bones', 'attachments', 'events', 'collisions', 'gameLight', 'cycle', 'loopAll', 'sounds']) $(`show-${key}`).checked = show[key]
                points.dirty = true
            }
            if (data.tileset) vscode.postMessage({type: 'tileset', letter: data.tileset})
            if (data.graphics !== undefined) setGraphics(data.graphics)
            if (data.fit) frame(!!data.square)
            if (data.camera) {
                // Degrees: round the model, above it; the distance times the fit's.
                if (typeof data.camera.yaw === 'number') state.yaw = data.camera.yaw * Math.PI / 180
                if (typeof data.camera.pitch === 'number') state.pitch = data.camera.pitch * Math.PI / 180
                if (typeof data.camera.zoom === 'number' && data.camera.zoom > 0) state.distance /= data.camera.zoom
            }
            if (data.framing !== undefined) setFraming(data.framing)
            if (data.frameBox) {
                Object.assign(frameBox, data.frameBox)
                placeBox()
            }
            // A square frame of `square` pixels, in the middle (a script's:
            // a preview): the box, and the scale making it so many.
            if (data.square) {
                // A portrait is seen through its own camera, as the game
                // shows it: its backdrop is far wider than what's in it.
                const cams = state.info?.cameras ?? []
                const names = (state.info?.sequences ?? []).map(q => q.name)
                state.portrait = cams.length > 0 && (!!data.portrait || (names.length > 0 && names.every(n => /^portrait/i.test(n))))
                show.camera = state.portrait ? Math.max(0, cams.findIndex(c => /portrait/i.test(c.name))) : -1
                // Else a square of `square` px round what the model draws over
                // its animation (a probe of the whole view, small, first),
                // a little room about it; nothing found: the view's middle.
                setFraming(true)
                const r = canvas.getBoundingClientRect()
                const dpr = window.devicePixelRatio || 1
                Object.assign(frameBox, {x: 0, y: 0, w: 1, h: 1})
                placeBox()
                const look = () => captureFrames({fps: 15, angles: 1, transparent: true, probe: true, scale: 192 / (Math.max(r.width, r.height) * dpr)})
                // Out of the view (what it says of its size is less than what
                // it draws: a spell's wave): from farther, till it's all in.
                const cut = b => b.x < 0.01 || b.y < 0.01 || b.x + b.w > 0.99 || b.y + b.h > 0.99
                const whole = async probe => {
                    let d = probe.error ? null : drawnBox(probe)
                    for (let i = 0; i < 4 && d && cut(d); i++) {
                        state.distance *= 1.6
                        probe = await look()
                        d = probe.error ? null : drawnBox(probe)
                    }
                    return [probe, d]
                }
                let [probe, d] = await whole(state.portrait ? {error: 'its camera\'s'} : await look())
                // Nothing in it (a missile's `Stand` of a moment, a beam's
                // all in its `Birth`): the animation with the most.
                if (!d && !probe.error) {
                    const own = state.info.sequence
                    let best = null
                    for (let i = 0; i < state.info.sequences.length; i++) {
                        if (i === own) continue
                        await showSequence(i)
                        const p = await look()
                        const all = p.error ? 0 : Math.max(...p.lit.map(l => l.all))
                        if (all > (best?.all ?? 0)) best = {i, all}
                    }
                    if (state.info.sequence !== (best?.i ?? own)) await showSequence(best?.i ?? own)
                    if (best) [probe, d] = await whole(await look())
                }
                state.stillAt = d ? stillAt(probe) : 0
                let side = Math.min(r.width, r.height) * (state.portrait ? 1 : 0.94)
                let cx = r.width / 2, cy = r.height / 2
                if (d) {
                    side = Math.min(Math.max(d.w * r.width, d.h * r.height) * 1.08, Math.min(r.width, r.height))
                    // (Not so small a part of the view that all of it is past what's drawn at once.)
                    side = Math.max(side, Math.max(r.width, r.height) * data.square / 8192)
                    cx = Math.min(Math.max((d.x + d.w / 2) * r.width, side / 2), r.width - side / 2)
                    cy = Math.min(Math.max((d.y + d.h / 2) * r.height, side / 2), r.height - side / 2)
                }
                Object.assign(frameBox, {w: side / r.width, h: side / r.height, x: (cx - side / 2) / r.width, y: (cy - side / 2) / r.height})
                placeBox()
                state.frameScale = data.square / (side * dpr)
            }
            if (data.frames) {
                // (A script's: at most so many frames, fewer a second for a long one.)
                const {max, ...frames} = data.frames
                state.frameMax = max
                for (const [k, v] of Object.entries(frames)) {
                    const el = $(`frames-${k}`)
                    if (el.type === 'checkbox') el.checked = v
                    else el.value = String(v)
                }
                vscode.postMessage({type: 'framesStart', options: framesOptions(), name: data.name ?? framesName(), to: data.to})
            }
            if (data.layers) {
                layers = data.layers
                $('layers').hidden = false
                showLayers()
                sendLayers()
            }
            if (data.change) change(...data.change)
            if (data.sequences !== undefined) {
                $('sequences').hidden = !data.sequences
                sequencesPanel()
            }
            if (typeof data.camera === 'number') {
                show.camera = data.camera
                $('camera').value = String(show.camera)
                say()
            }
            if (data.openCameras) {
                state.openEmitters ??= new Set()
                for (const c of state.info.cameras ?? []) state.openEmitters.add('cam:' + c.name)
                particles()
            }
            if (data.openLight || data.openAttachments) {
                state.openEmitters ??= new Set()
                for (const l of data.openLight ? state.info.lights ?? [] : (state.info.extras ?? []).filter(e => e.kind === 'attachment')) state.openEmitters.add(l.name)
                particles()
            }
            if (data.particles !== undefined) {
                $('particles').hidden = !data.particles
                document.body.classList.toggle('with-particles', data.particles)
                particles()
            }
            for (const name of ['materials', 'textures', 'sanity']) if (data[name] !== undefined) sidePanel(name, data[name])
            if (data.openTexture !== undefined) $('textures').querySelector(`[data-act="open-texture"][data-t="${data.openTexture}"]`)?.click()
            if (data.run) {
                if (data.bone) $('rig-bone').value = data.bone
                if (data.parent !== undefined) $('parent-bone').value = data.parent
                if (data.name !== undefined) $('bone-name').value = data.name
                run(data.run)
            }
            say()
            return
        }
        if (data.type === 'sanityModel') {
            runSanity(data.bytes ? data.bytes.buffer.slice(data.bytes.byteOffset, data.bytes.byteOffset + data.bytes.byteLength) : data.text)
            return
        }
        if (data.type === 'framesGo') {
            captureFrames(data.options).then(r => vscode.postMessage({type: 'framesEnd', ...r}))
            return
        }
        if (data.type === 'framesDone') {
            state.framesSaid = data
            $('frames-said').textContent = data.ok ? `${data.files.length} file(s) written: ${data.notes.join('; ')}` : data.error
            say()
            return
        }
        if (data.type === 'soundData') {
            const resolve = sound.resolve?.get(data.path)
            if (!data.ok) {
                sound.failed = data.error
                sound.buffers.set(data.path, null)
                resolve?.(null)
                return
            }
            const ctx = audio()
            const bytes = data.bytes.buffer.slice(data.bytes.byteOffset, data.bytes.byteOffset + data.bytes.byteLength)
            ;(ctx ? ctx.decodeAudioData(bytes) : Promise.reject(new Error('no audio')))
                .then(b => {
                    sound.buffers.set(data.path, b)
                    resolve?.(b)
                }, err => {
                    sound.failed = `${data.path}: ${err?.message ?? err}`
                    sound.buffers.set(data.path, null)
                    resolve?.(null)
                })
            return
        }
        if (data.type === 'exported') {
            state.said = data.ok ? `Written to ${data.to}${data.notes?.length ? `: ${data.notes.join('; ')}` : ''}` : data.error
            $('said').textContent = state.said
            say()
            return
        }
        if (data.type === 'edited') {
            state.busy = false
            state.said = data.ok ? data.said.join('; ') : data.error
            $('said').textContent = state.said
            $('said').classList.toggle('bad', !data.ok)
            if (!state.keep || !data.ok) {
                state.picked.clear()
                if (!data.ok) state.pickedBones.clear()
            }
            showPicked()
            return
        }
        if (data.type === 'games') {
            // In no project: the game its files come from, chosen here.
            const none = data.current ? '' : '<option value="" disabled selected>not chosen</option>'
            $('game').innerHTML = none + data.list.map(g => `<option value="${esc(g.folder)}" title="${esc(g.folder)}">${esc(g.name)} — ${esc(g.version)}</option>`).join('')
            if (data.current) $('game').value = data.current
            $('game').disabled = !data.list.length
            $('game-line').hidden = false
            return
        }
        if (data.type !== 'view') return
        const info = data.info
        // A project made around it since: the project's game.
        if (info.project) $('game-line').hidden = true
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
        for (const [id, none] of [['rig-bone', ''], ['parent-bone', '(at the top)']]) {
            const el = $(id)
            const kept = el.value
            el.innerHTML = (none ? `<option value="">${none}</option>` : '') + (info.bones ?? []).map(b => `<option value="${esc(b.name)}">${esc(b.name)}${b.kind === 'helper' ? ' (helper)' : ''}</option>`).join('')
            if ([...el.options].some(o => o.value === kept)) el.value = kept
        }
        $('export-classic').disabled = info.version <= 800
        $('export-reforged').disabled = info.version > 800
        if (!$('layers').hidden && !$('layers').contains(document.activeElement)) showLayers()
        const g = $('graphics')
        g.value = info.graphics ?? ''
        g.options[1].disabled = !info.gameModel
        g.options[2].disabled = !info.gameModel || !info.reforged
        g.disabled = !info.gameModel
        g.title = info.gameModel ? `The game's ${info.gameModel}` : "The game hasn't a model of its name"
        $('game-shown').hidden = info.shown !== 'game'
        $('game-shown').textContent = info.shown === 'game' ? `The game's ${info.graphics.toUpperCase()} ${info.gameModel}: shown, not this file (Graphics: This file to edit it)` : ''
        $('edit').disabled = $('animate').disabled = info.shown === 'game'
        light.set({terrain: new Float32Array(0), units: new Float32Array(info.light ?? []), fog: null})
        $('tileset').innerHTML = (info.tilesets ?? []).map(([l, n]) => `<option value="${esc(l)}">${esc(n)}</option>`).join('')
        $('tileset').value = info.tileset
        $('tileset').disabled = !(info.tilesets ?? []).length
        $('camera').innerHTML = '<option value="-1">The view\'s own</option>' + (info.cameras ?? []).map((c, i) => `<option value="${i}">${esc(c.name)}</option>`).join('')
        if (show.camera >= (info.cameras ?? []).length) show.camera = -1
        $('camera').value = String(show.camera)
        const missing = info.textures.filter(t => t.error)
        $('name').textContent = info.name || info.path.split(/[\\/]/).pop()
        $('name').title = info.path
        $('about').textContent = `version ${info.version} · ${info.geosets} geosets, ${info.vertices} vertices, ${info.triangles} triangles · ${info.nodes} bones and helpers · ${info.sequences.length} animations · ${info.materials.length} materials, ${info.textures.length} textures${missing.length ? ` (${missing.length} not found)` : ''}`
        $('about').title = missing.map(t => t.error).join('\n')
        if (objects) {
            const msg = EditorProtocol.decode(EditorProtocol.KIND.OBJECTS, data.body)
            objects.set(msg)
            // What's seen of it at its animation's start: what's framed.
            state.box = msg.models[0]?.geosets.length ? EditorObjects.standing(msg.models[0]) : null
            // Their pictures, for the panels.
            if (msg.firstTexture === 0) pictures.clear()
            for (const t of msg.textures) if (t.width && !t.error && t.rgba?.length >= t.width * t.height * 4) pictures.set(pictureKey(t.path), t)
            place()
            state.mesh = new Map((msg.models[0]?.geosets ?? []).map(g => [g.index, g.positions]))
        }
        if (!state.framed) {
            frame()
            state.framed = true
        }
        particles()
        sequencesPanel()
        // Playing: from its start; still: at the frame it was (asked for exactly).
        if (state.playing && (info.at === null || info.at === undefined) && state.whenPlayed) {
            state.whenPlayed()
            state.whenPlayed = null
        }
        if (state.playing) state.start = performance.now()
        else if (bounds()) {
            state.paused = Math.min(state.paused, bounds().end - bounds().start)
            if (state.mode !== 'edit' && info.at !== Math.round(bounds().start + state.paused)) askAt()
        }
        materials()
        textures()
        askSanity()
        showFrame()
        showPicked()
    })
    if (!gl) $('error').textContent = 'WebGL 2 is off here: the model can\'t be drawn.'
    setTool('select')
    vscode.postMessage({type: 'ready'})
})()
