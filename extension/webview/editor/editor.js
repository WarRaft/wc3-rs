/* global acquireVsCodeApi, EditorProtocol, EditorCamera, EditorTerrain, EditorObjects, EditorOverlays, EditorHandles, EditorLight, EditorMapSettings, onlySwitch */

/**
 * The World Editor's page: it draws what the editor's process
 * (`wc3 editor`) sends and sends back what the user does; it never works
 * the map out itself. Frames come from the extension as `{type: 'frame',
 * kind, body}` and go to it as `{type: 'frame', data}` (see
 * `world-editor.js`); `{type: 'map'}` and `{type: 'error'}` tell the
 * extension what the page shows (its title, the tests); `{type: 'look'}`
 * from it points the camera.
 */
(() => {
    'use strict'
    const vscode = acquireVsCodeApi()
    const {encode, decode, SHAPES} = EditorProtocol
    const $ = id => document.getElementById(id)
    const send = data => vscode.postMessage({type: 'frame', data})

    const canvas = $('view')
    const gl = canvas.getContext('webgl2', {antialias: true})
    let terrain = null
    // The terrain message last sent (the tests ask its corners).
    let lastTerrain = null
    let objects = null
    let lines = null
    /** The map's sky (`Sky`), null without one; the grid shown (G). */
    let sky = null
    let grid = false
    let shaderError = ''
    try {
        terrain = gl && new EditorTerrain.Terrain(gl)
        objects = gl && new EditorObjects.Objects(gl)
        lines = gl && new EditorOverlays.Lines(gl)
    } catch (e) {
        shaderError = e.message
    }
    const light = new EditorLight.Light()
    if (gl && !shaderError) light.lamps = new EditorLight.Lamps(gl)
    /** The models' lights anew: where they stand, or the ground, changed. */
    let lampsStale = false
    function setLamps() {
        lampsStale = false
        if (objects && terrain?.terrain) light.lamps?.set(objects.models, (objects.instanceData ?? []).map(d => objects.shown(d)), EditorObjects.INSTANCE, terrain.terrain, (x, y) => terrain.heightAt(x, y))
    }
    /** Where the camera was before `focusEffect`. */
    let focusedFrom = null
    let lightNotes = []
    let skyNotes = []
    const camera = new EditorCamera.Camera()
    camera.heightAt = (x, y) => terrain?.heightAt(x, y) ?? 0
    camera.smoothHeightAt = (x, y, sigma) => terrain?.smoothHeightAt(x, y, sigma) ?? 0
    let placed = false
    let mapNotes = []
    let drawnSaid = false
    /** The time (seconds) the last picture's animations were at. */
    let drawnTime = 0
    /** How things are drawn (at `time`), for what's clicked to be met as it's seen. */
    const poseNow = (time = drawnTime) => ({time, still: !seen().animate, ...camera.basis(), forward: camera.direction})
    let overlayNotes = []

    function draw(now) {
        const dpr = window.devicePixelRatio || 1
        const w = Math.max(1, Math.round(canvas.clientWidth * dpr))
        const h = Math.max(1, Math.round(canvas.clientHeight * dpr))
        if (canvas.width !== w || canvas.height !== h) {
            canvas.width = w
            canvas.height = h
        }
        if (!gl) return
        if (terrain?.ready) drawPreview(now)
        gl.viewport(0, 0, w, h)
        // (The game's own is black.)
        if (show.gameView) gl.clearColor(0, 0, 0, 1)
        else gl.clearColor(0.08, 0.09, 0.1, 1)
        gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT)
        if (terrain?.ready) {
            const mvp = camera.matrix(w / h)
            const hours = light.now(now / 1000, show.cycle)
            showHours(hours)
            const shown = seen()
            const {right, up} = camera.basis()
            const {forward} = camera.axes()
            const from = {right, up, forward, view: camera.direction, eye: camera.eye()}
            terrain.light = light
            terrain.hours = hours
            terrain.eye = camera.eye()
            terrain.showShadows = shown.shadows
            terrain.grid = grid && !show.gameView
            light.showFog = shown.fog
            light.showLamps = shown.lamps
            light.lamps?.update(shown.animate ? now / 1000 : 0)
            if (shown.sky) sky?.drawSky(mvp, from, light, hours, sky.light)
            terrain.draw(mvp, now / 1000)
            drawnTime = now / 1000
            objects?.draw(mvp, drawnTime, from, light, hours)
            terrain.drawMarks(mvp)
            if (!show.gameView) lines?.draw(mvp, {...show, cameraPicked: show.cameras, symmetry: true, symmetryDraft: true, area: true, block: true})
        }
    }

    /**
     * The model looked at (`looked`) in its own little picture: drawn in this
     * canvas' corner before the view is, copied from there (its models are
     * this one's). About 30 times a second.
     */
    function drawPreview(now) {
        const p = looked()
        if (!p || !objects || now - previewAt < 30) return
        const to = p.canvas
        if (!to.clientWidth || !to.clientHeight) return
        previewAt = now
        const dpr = window.devicePixelRatio || 1
        const [w, h] = [Math.min(canvas.width, Math.round(to.clientWidth * dpr)), Math.min(canvas.height, Math.round(to.clientHeight * dpr))]
        if (to.width !== w || to.height !== h) Object.assign(to, {width: w, height: h})
        gl.viewport(0, 0, w, h)
        gl.enable(gl.SCISSOR_TEST)
        gl.scissor(0, 0, w, h)
        gl.clearColor(0.13, 0.14, 0.16, 1)
        gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT)
        // Another model: all of it, from the side the last was seen from.
        if (previewOf !== p.model) Object.assign(previewView, {zoom: 1, pan: [0, 0]})
        previewOf = p.model
        // Turning by itself till it's taken hold of.
        if (previewView.turning) previewView.yaw += Math.min(100, now - previewLast) * 0.0006
        previewLast = now
        objects.portrait(p.model, p.floats, w / h, previewView, now / 1000)
        gl.disable(gl.SCISSOR_TEST)
        to.getContext('2d').drawImage(canvas, 0, canvas.height - h, w, h, 0, 0, w, h)
    }
    var previewAt = 0, previewLast = 0, previewOf = -1
    /** How a preview's seen at first: from the front, a little aside and above. */
    const previewStart = () => ({yaw: 0.5 - Math.PI / 2, pitch: 0.3, zoom: 1, pan: [0, 0], turning: true})
    var previewView = previewStart()
    /**
     * A preview's canvas moved by the mouse and the trackpad as the model
     * viewer's: a drag turns it, a right (middle, Shift) one moves it, the
     * wheel or a pinch brings it nearer, a double click: as it was at first.
     */
    function turnable(c) {
        c.dataset.tip = 'Preview'
        c.dataset.more = 'Drag: turn. Wheel: nearer, farther. Right drag (or Shift): move. Double click: as it was'
        let drag = null
        const turn = (dx, dy) => {
            previewView.turning = false
            previewView.yaw -= dx * 0.01
            previewView.pitch = Math.max(-1.5, Math.min(1.5, previewView.pitch + dy * 0.01))
        }
        const pan = (dx, dy) => {
            previewView.turning = false
            const k = 2 * Math.tan(EditorObjects.PORTRAIT / 2) * previewView.zoom / c.clientHeight
            previewView.pan = [previewView.pan[0] - dx * k, previewView.pan[1] + dy * k]
        }
        c.addEventListener('contextmenu', e => e.preventDefault())
        c.addEventListener('pointerdown', e => {
            drag = {x: e.clientX, y: e.clientY, pan: e.button !== 0 || e.shiftKey}
            // (A test's pointer isn't one to hold.)
            if (e.isTrusted) c.setPointerCapture(e.pointerId)
        })
        c.addEventListener('pointermove', e => {
            if (!drag) return
            const [dx, dy] = [e.clientX - drag.x, e.clientY - drag.y]
            Object.assign(drag, {x: e.clientX, y: e.clientY})
            if (drag.pan) pan(dx, dy)
            else turn(dx, dy)
        })
        for (const end of ['pointerup', 'pointercancel']) c.addEventListener(end, () => { drag = null })
        c.addEventListener('dblclick', () => { previewView = previewStart() })
        Gestures.listen(c, {
            zoom: k => { previewView.zoom = Math.max(0.05, Math.min(20, previewView.zoom * Math.exp(k))) },
            scroll: (dx, dy, e) => e.shiftKey ? pan(dx, dy) : turn(dx * 0.5, dy * 0.5),
        })
    }

    // For the tests: the picture's blocks over a run of frames, and
    // the blinks among them (a block unlike the frames on both sides of
    // it, which are like each other).
    let flicker = null
    const BLOCK = 32
    function flickerFrame() {
        const w = canvas.width
        const h = canvas.height
        const px = new Uint8Array(w * h * 4)
        gl.readPixels(0, 0, w, h, gl.RGBA, gl.UNSIGNED_BYTE, px)
        const bw = Math.floor(w / BLOCK)
        const bh = Math.floor(h / BLOCK)
        const sums = new Float32Array(bw * bh)
        for (let y = 0; y < bh * BLOCK; y += 2) {
            for (let x = 0; x < bw * BLOCK; x += 2) {
                const i = (y * w + x) * 4
                sums[Math.floor(y / BLOCK) * bw + Math.floor(x / BLOCK)] += px[i] + px[i + 1] + px[i + 2]
            }
        }
        const n = (BLOCK / 2) * (BLOCK / 2) * 3
        flicker.frames.push(sums.map(v => v / n))
        // A block watched (for the tests): its region, three blocks wide,
        // every frame, rows top to bottom.
        if (flicker.watch) {
            const size = BLOCK * 3
            const x0 = Math.max(0, (flicker.watch.x - 1) * BLOCK)
            const y0 = Math.max(0, (flicker.watch.y - 1) * BLOCK)
            const crop = new Uint8Array(size * size * 4)
            for (let y = 0; y < size; y++) {
                const from = ((y0 + size - 1 - y) * w + x0) * 4
                crop.set(px.subarray(from, from + size * 4), y * size * 4)
            }
            flicker.crops.push(crop)
        }
        if (flicker.frames.length < flicker.want) return
        const f = flicker.frames
        let blinks = 0
        const where = []
        for (let i = 1; i + 1 < f.length; i++) {
            for (let b = 0; b < f[i].length; b++) {
                const around = Math.abs(f[i - 1][b] - f[i + 1][b])
                const jump = Math.min(Math.abs(f[i][b] - f[i - 1][b]), Math.abs(f[i][b] - f[i + 1][b]))
                if (jump > 25 && around < 6) {
                    blinks++
                    // Where, in the view's terms too (-1 to 1, y up): to click there.
                    const [bx, by] = [b % bw, Math.floor(b / bw)]
                    if (where.length < 10) where.push({frame: i, x: bx, y: by, jump: Math.round(jump), vx: ((bx + 0.5) * BLOCK / w) * 2 - 1, vy: ((by + 0.5) * BLOCK / h) * 2 - 1})
                }
            }
        }
        // The watched block's region at the first blink of it and the frames
        // on both sides.
        const at = flicker.watch && where.find(p => p.x === flicker.watch.x && p.y === flicker.watch.y)
        const crops = at ? [at.frame - 1, at.frame, at.frame + 1].map(i => Array.from(flicker.crops[i])) : undefined
        vscode.postMessage({type: 'flicker', flicker: {frames: f.length, blocks: f[0].length, blinks, where, crops, size: BLOCK * 3}})
        flicker = null
    }

    // Keys held move the camera a little every frame.
    /** The keys held that move the camera: the action (`ACTIONS`) of each. */
    const held = new Map()
    let last = performance.now()
    function frame(now) {
        const dt = Math.min(0.1, (now - last) / 1000)
        last = now
        const speed = 40 * dt
        const going = new Set(held.values())
        const k = way => going.has(`view.${way}`) ? 1 : 0
        const dx = k('right') - k('left')
        const dy = k('down') - k('up')
        const dz = k('raise') - k('lower')
        if (dx || dy) camera.move(dx * speed, dy * speed)
        if (dz) camera.elevate(dz * speed)
        // The ground being raised or lowered under it: the camera's height
        // kept till the stroke's done (else it rises with the ground and
        // the rest seems to sink); then on the ground, as the game's.
        if (!stroke || isPathing(brush.tool) || dx || dy || dz) camera.update()
        draw(now)
        showHandles()
        if (flicker) flickerFrame()
        drawMinimap()
        requestAnimationFrame(frame)
    }
    requestAnimationFrame(frame)

    // A button let go outside the page (outside VS Code even) never says
    // so: the next move over the page without it, or the page losing the
    // focus, lets it go as a mouseup would (each drag's own ends then).
    const pressed = new Set()
    const BUTTON_BITS = [1, 4, 2]
    let lastMouse = {x: 0, y: 0}
    function letGo(buttons) {
        for (const b of [...pressed]) {
            if (buttons & (BUTTON_BITS[b] ?? 0)) continue
            pressed.delete(b)
            window.dispatchEvent(new MouseEvent('mouseup', {button: b, clientX: lastMouse.x, clientY: lastMouse.y}))
            window.dispatchEvent(new PointerEvent('pointerup', {button: b, clientX: lastMouse.x, clientY: lastMouse.y}))
        }
    }
    window.addEventListener('mousedown', e => { pressed.add(e.button) }, true)
    window.addEventListener('mouseup', e => { pressed.delete(e.button) }, true)
    window.addEventListener('mousemove', e => {
        lastMouse = {x: e.clientX, y: e.clientY}
        letGo(e.buttons)
    }, true)
    window.addEventListener('blur', () => letGo(0))

    let drag = null
    canvas.addEventListener('contextmenu', e => e.preventDefault())
    // A click: what's under it, asked of the editor (it answers Picked);
    // with a tool, a stroke (below).
    canvas.addEventListener('click', e => {
        if (!terrain?.ready || brush.tool !== 'select') return
        const r = canvas.getBoundingClientRect()
        const nx = ((e.clientX - r.left) / r.width) * 2 - 1
        const ny = 1 - ((e.clientY - r.top) / r.height) * 2
        clearTimeout(pickAgain)
        // A double click's second: what the first picked stays.
        if (e.detail > 1) return
        // Again at the same place: the next one there, unless it's the
        // first of a double click (on the one picked).
        if (!e.shiftKey && samePick(nx, ny)) pickAgain = setTimeout(() => pickAt(nx, ny), 300)
        else pickAt(nx, ny, e.shiftKey)
    })
    let pickAgain = 0
    /** The last click that picked: where in the view, the camera then. */
    let lastPick = null
    const cameraNow = () => JSON.stringify([camera.eye(), camera.direction])
    function samePick(nx, ny) {
        const r = canvas.getBoundingClientRect()
        return !!selected && !group.length && !!lastPick && lastPick.camera === cameraNow()
            && Math.abs(nx - lastPick.nx) * r.width / 2 < 4 && Math.abs(ny - lastPick.ny) * r.height / 2 < 4
    }
    /** What's at a point of the view (-1 to 1, y up) picked; at the last one, the next there (from the inner to the outer). */
    function pickAt(nx, ny, adds = false) {
        const r = canvas.getBoundingClientRect()
        const {origin, dir} = camera.ray(nx, ny, r.width / r.height)
        const after = !adds && samePick(nx, ny) ? selected : null
        // Clicked again: as it was at the first click, though all moves.
        if (!after) lastPick = {nx, ny, camera: cameraNow(), time: drawnTime}
        pickAdds = adds
        send(encode.pick(origin, dir, poseNow(lastPick.time), seen().helpers, after, show.pickKinds & shownKinds()))
    }
    canvas.addEventListener('mousedown', e => {
        if (document.activeElement instanceof HTMLElement && document.activeElement !== document.body) {
            document.activeElement.blur()
        }
        if (e.button === 2 || e.button === 1) {
            drag = {x: e.clientX, y: e.clientY, turn: e.button === 1 || e.ctrlKey}
        }
    })
    window.addEventListener('mouseup', () => { drag = null })
    window.addEventListener('mousemove', e => {
        if (!drag) return
        const dx = e.clientX - drag.x
        const dy = e.clientY - drag.y
        drag.x = e.clientX
        drag.y = e.clientY
        if (drag.turn || e.ctrlKey) camera.turn(dx, dy)
        else camera.move(-dx * 0.025, -dy * 0.025)
    })
    // (Two fingers as the right drag; with Alt, as Ctrl and it.)
    Gestures.listen(canvas, {
        zoom: k => camera.zoom(k),
        scroll: (dx, dy, e) => e.altKey ? camera.turn(dx, dy) : camera.move(-dx * 0.025, -dy * 0.025),
    })
    // (On the document: before the page's own listeners on the window, VS
    // Code's among them, which gives it every key that comes there.)
    document.addEventListener('keydown', e => {
        const typing = e.target instanceof HTMLInputElement || e.target instanceof HTMLSelectElement || e.target instanceof HTMLTextAreaElement
        const inTriggers = $('trg-root').contains(/** @type {Node} */ (e.target))
        if (e.code === 'Escape') {
            // The first of what's there to let go or close: a pick on the
            // map for a trigger's parameter, the controls' window, the
            // stamp held, the selection's window, the tool.
            const close = mapPick ? () => endMapPick(null)
                : !$('help').hidden ? () => showHelp(false)
                    : stamp ? dropStamp
                        : show.selection ? () => showSelection(false)
                            : brush.tool !== 'select' && !typing && !inTriggers && !e.ctrlKey && !e.metaKey ? () => pickTool('select') : null
            if (!close) return
            e.preventDefault()
            close()
            return
        }
        // (A panel's own key: it had it.)
        if (e.defaultPrevented) return
        const combo = EditorKeys.comboOf(e)
        if (!combo || !pressKey(combo, {typing, inTriggers, repeat: e.repeat, base: EditorKeys.baseOf(e)})) return
        e.preventDefault()
        e.stopPropagation()
        lastPress = {combo, time: performance.now()}
    })
    /** The key the page had last: VS Code's command of the same press isn't another. */
    let lastPress = {combo: '', time: 0}
    /**
     * A key pressed: its action done; false: it's nobody's here (then
     * it's the page's or VS Code's).
     */
    function pressKey(combo, {typing = false, inTriggers = false, repeat = false, base = null} = {}) {
        let action = keys.action(combo)
        // The camera's go with Shift or Alt held too (a drag's).
        if (!action?.hold && !combo.startsWith('Ctrl+') && base) {
            const plain = keys.action(base)
            if (!action && plain?.hold) action = plain
        }
        if (!action) return false
        // While typing, in the trigger editor: only what no text has a use for.
        if ((typing || inTriggers) && !(action.anywhere && /^(Ctrl\+|(Alt\+)?(Shift\+)?F\d)/.test(combo))) return false
        // (The trigger editor's history is its own.)
        if (inTriggers && action.id !== 'save' && combo.startsWith('Ctrl+') && !/F\d+$/.test(combo)) return false
        if (!$('help').hidden && action.id !== 'help') return false
        if (action.hold) {
            if (!base) return false
            held.set(base, action.id)
            return true
        }
        if (repeat && !action.repeat) return true
        return action.run() !== false
    }
    window.addEventListener('keyup', e => {
        held.delete(EditorKeys.baseOf(e))
    })
    window.addEventListener('blur', () => held.clear())

    // The layers over the map: each a button and a key, what's shown kept
    // with the page's state.
    const TOGGLES = [
        {key: 'pathing', label: 'Pathing', icon: 'person-walking', keys: ['P'], title: 'The pathing map (war3map.wpm) and the destructables\' over it, as the game lays it: blockers, a bridge\'s deck walked on; of what\'s hidden too'},
        {key: 'doodads', label: 'Doodads', icon: 'mountain-sun', keys: ['Ctrl+D'], title: 'Doodads drawn (hidden: not picked either); their pathing still shown with the pathing'},
        {key: 'destructableModels', label: 'Destructables', icon: 'tree', keys: ['O'], title: 'Destructables drawn: trees, gates, bridges (hidden: not picked either); their pathing still shown with the pathing'},
        {key: 'units', label: 'Units', icon: 'person', keys: ['Ctrl+U'], title: 'Units and items drawn (hidden: not picked either)'},
        {key: 'regions', label: 'Regions', icon: 'vector-square', keys: ['Ctrl+R']},
        {key: 'cameras', label: 'Cameras', icon: 'video', keys: ['Ctrl+M']},
        {key: 'bounds', label: 'Bounds', icon: 'expand', keys: ['B'], title: 'The camera\'s bounds and the playable area'},
        {key: 'minimap', label: 'Minimap', icon: 'map'},
        {key: 'selection', label: 'Selection', icon: 'arrow-pointer', keys: ['I'], title: 'What\'s picked: where it stands, its facing and scale; several things: moved, turned, scaled together'},
        {key: 'animate', label: 'Animate', icon: 'film', keys: ['N'], title: 'What stands on the map moving'},
        {key: 'helpers', label: 'Click helpers', icon: 'cube', keys: ['K'], title: 'Cubes to pick and move by what has nothing to click: lights, effects, things without a model, and the types World Editor gives one (useClickHelper)'},
        {key: 'shadows', label: 'Shadows', icon: 'circle-half-stroke', keys: ['S']},
        {key: 'lamps', label: 'Lights', icon: 'lightbulb', keys: ['L'], title: 'The lights of the models placed: torches, lamps, light sources'},
        {key: 'collisions', label: 'Collisions', icon: 'object-ungroup', keys: ['J'], title: 'What\'s placed, moved or pasted not on others, as in World Editor (with Shift: doodads on doodads); off, anything on anything, on the grid all the same: a tree growing out of a rock'},
        {key: 'fog', label: 'Fog', icon: 'smog', keys: ['F']},
        {key: 'sky', label: 'Sky', icon: 'cloud', title: 'The sky the map\'s script sets (SetSkyModel): around, and through see-through ground'},
        {key: 'cycle', label: 'Day cycle', icon: 'sun', title: 'The time of day going round'},
        {key: 'gameCamera', label: 'Game camera', icon: 'mountain', keys: ['C'], title: 'Moved, the camera follows the ground as the game\'s does (into hollows, up hills); off, the developer\'s goes to it slowly, no jump at a cliff'},
        {key: 'gameView', label: 'Game view', icon: 'eye', keys: ['V'], title: 'The map as the game shows it: its lights, shadows, fog and sky, nothing of the editor\'s (grid, pathing, regions, frames). Off, the layers are as they were'},
    ]
    /** What the game view has shown and not, over the layers' switches. */
    const GAME_VIEW = {pathing: false, regions: false, cameras: false, bounds: false, helpers: false, doodads: true, destructableModels: true, units: true, animate: true, shadows: true, lamps: true, fog: true, sky: true}
    /** What's shown now. */
    const seen = () => show.gameView ? {...show, ...GAME_VIEW} : show
    const macKeys = /Mac/.test(navigator.platform)
    const click = id => () => {
        if ($(id).disabled) return false
        $(id).click()
    }
    /** One of the brush's sizes (World Editor's Ctrl+1 ...), or by `more` (-1, 1) of its steps. */
    function sizeBrush(size, more = 0) {
        const lays = brushKind()
        if (!lays) return false
        setSize(more ? brush[lays.key] + more * lays.step : size)
    }
    /** The stamp held, else what's picked, turned. */
    function turnKey(angle) {
        if (stamp) turnStamp(angle)
        else if (selected) turnPicked(angle)
        else return false
    }
    /** What's picked raised (the game's units; its doodads and destructables: the rest stands on the ground). */
    function liftKey(by) {
        if (!picks().some(t => t.file === 0)) return false
        endShift()
        send(encode.groupShift(true, picks(), [0, 0, by], 0, true, [1, 1, 1]))
        send(encode.strokeEnd())
    }
    const tool = (name, kind) => () => {
        if (stamp) dropStamp()
        pickTool(name, kind)
    }
    /** The step things are raised by (the game's units), with Shift the drag's too. */
    const LIFT = EditorHandles.LIFT
    /**
     * What has a key (`keys.js`): `run` does it (false: nothing to do it
     * to, the key's the page's); `keys` its own; `hold`: as long as it's
     * held; `repeat`: again as the key repeats; `anywhere`: while typing
     * too (with Ctrl, or an F key). World Editor's where it has one.
     */
    const ACTIONS = [
        {part: 'Tools', id: 'tool.select', label: 'Select', keys: ['Space'], run: tool('select')},
        {part: 'Tools', id: 'tool.terrain', label: 'Terrain', keys: ['T'], run: tool('terrain')},
        {part: 'Tools', id: 'tool.units', label: 'Units', keys: ['U'], run: tool('place', 2)},
        {part: 'Tools', id: 'tool.items', label: 'Items', keys: [], run: tool('place', 3)},
        {part: 'Tools', id: 'tool.doodads', label: 'Doodads', keys: ['D'], run: tool('place', 0)},
        {part: 'Tools', id: 'tool.destructables', label: 'Destructables', keys: [], run: tool('place', 1)},
        {part: 'Tools', id: 'tool.regions', label: 'Regions', keys: ['R'], run: tool('regions')},
        {part: 'Tools', id: 'tool.cameras', label: 'Cameras', keys: ['M'], run: tool('cameras')},
        {part: 'Tools', id: 'tool.sounds', label: 'Sounds', keys: ['F5'], anywhere: true, run: tool('sounds')},
        {part: 'Tools', id: 'tool.symmetry', label: 'Symmetry', keys: [], run: tool('symmetry')},
        {part: 'Things picked', id: 'picked.open', label: 'What\'s picked, in a window', keys: ['Enter', 'Num Enter'], run: () => (selected || area) && !show.selection ? showSelection(true) : false},
        {part: 'Things picked', id: 'picked.left', label: 'Turn by 15° to the left (the stamp too)', keys: ['Q'], repeat: true, run: () => turnKey(Math.PI / 12)},
        {part: 'Things picked', id: 'picked.right', label: 'Turn by 15° to the right (the stamp too)', keys: ['E'], repeat: true, run: () => turnKey(-Math.PI / 12)},
        {part: 'Things picked', id: 'picked.leftQuarter', label: 'Turn by 90° to the left (the stamp too)', keys: ['Shift+Q'], run: () => turnKey(Math.PI / 2)},
        {part: 'Things picked', id: 'picked.rightQuarter', label: 'Turn by 90° to the right (the stamp too)', keys: ['Shift+E'], run: () => turnKey(-Math.PI / 2)},
        {part: 'Things picked', id: 'picked.raise', label: `Raise by ${LIFT} (Z; doodads, destructables)`, keys: ['Shift+PageUp'], repeat: true, run: () => liftKey(LIFT)},
        {part: 'Things picked', id: 'picked.lower', label: `Lower by ${LIFT} (Z; doodads, destructables)`, keys: ['Shift+PageDown'], repeat: true, run: () => liftKey(-LIFT)},
        {part: 'Things picked', id: 'picked.delete', label: 'Delete (a region, a camera too)', keys: ['Delete', 'Backspace'], run: () => {
            if (brush.tool === 'regions' && selectedRegion !== null) $('region-delete').onclick()
            else if (brush.tool === 'cameras' && selectedCamera !== null) $('camera-delete').onclick()
            else if (selected) deletePicked()
            else return false
        }},
        {part: 'Things picked', id: 'picked.copy', label: 'Copy', keys: ['Ctrl+C'], run: () => brush.tool === 'select' && (selected || area) ? copy(false) : false},
        {part: 'Things picked', id: 'picked.cut', label: 'Cut', keys: ['Ctrl+X'], run: () => brush.tool === 'select' && (selected || area) ? copy(true) : false},
        {part: 'Things picked', id: 'picked.paste', label: 'Paste', keys: ['Ctrl+V'], run: () => brush.tool === 'select' ? paste(mouse.x, mouse.y, false) : false},
        {part: 'Things picked', id: 'picked.pasteOver', label: 'Paste, doodads on others', keys: ['Ctrl+Shift+V'], run: () => brush.tool === 'select' ? paste(mouse.x, mouse.y, true) : false},
        {part: 'Brush', id: 'brush.smaller', label: 'Smaller', keys: ['-', 'Num -'], repeat: true, run: () => sizeBrush(0, -1)},
        {part: 'Brush', id: 'brush.larger', label: 'Larger', keys: ['=', 'Num +'], repeat: true, run: () => sizeBrush(0, 1)},
        ...[1, 2, 3, 5, 8, 12].map((size, i) => ({part: 'Brush', id: `brush.size${size}`, label: `Size ${size}`, keys: [`Ctrl+${i + 1}`], anywhere: true, run: () => sizeBrush(size)})),
        ...Array.from({length: 9}, (_, i) => ({part: 'Brush', id: `brush.saved${i + 1}`, label: `Saved brush ${i + 1}`, keys: [String(i + 1)], run: () => { useBrush(i) }})),
        {part: 'Windows', id: 'window.tools', label: 'Palette', keys: ['A'], run: click('tools-open')},
        {part: 'Windows', id: 'window.brush', label: 'Brush', keys: [], run: click('brush-open')},
        {part: 'Windows', id: 'window.map', label: 'Map', keys: [], run: click('map-open')},
        {part: 'Windows', id: 'window.triggers', label: 'Triggers', keys: ['F4'], anywhere: true, run: click('triggers-open')},
        {part: 'Windows', id: 'window.info', label: 'Info', keys: [], anywhere: true, run: click('info-open')},
        {part: 'Windows', id: 'window.constants', label: 'Constants', keys: [], anywhere: true, run: click('constants-open')},
        {part: 'Windows', id: 'window.skin', label: 'Interface', keys: [], anywhere: true, run: click('skin-open')},
        {part: 'Windows', id: 'window.objects', label: 'Objects', keys: ['F6'], anywhere: true, run: click('objects-open')},
        {part: 'Windows', id: 'help', label: 'Controls', keys: ['F1'], anywhere: true, run: () => showHelp($('help').hidden)},
        {part: 'The map', id: 'undo', label: 'Undo', keys: ['Ctrl+Z'], repeat: true, anywhere: true, run: () => {
            endShift()
            send(encode.undo())
        }},
        {part: 'The map', id: 'redo', label: 'Redo', keys: macKeys ? ['Ctrl+Shift+Z'] : ['Ctrl+Shift+Z', 'Ctrl+Y'], repeat: true, anywhere: true, run: () => {
            endShift()
            send(encode.redo())
        }},
        {part: 'The map', id: 'history', label: 'History', keys: [macKeys ? 'Ctrl+Y' : 'Ctrl+H'], anywhere: true, run: () => toggleHistory($('history').hidden)},
        {part: 'The map', id: 'save', label: 'Save', keys: ['Ctrl+S'], anywhere: true, run: () => { save() }},
        {part: 'The map', id: 'testMap', label: 'Test map', keys: ['Ctrl+F9'], anywhere: true, run: click('test-map')},
        {part: 'The view', id: 'view.up', label: 'Move up', keys: ['ArrowUp'], hold: true},
        {part: 'The view', id: 'view.down', label: 'Move down', keys: ['ArrowDown'], hold: true},
        {part: 'The view', id: 'view.left', label: 'Move left', keys: ['ArrowLeft'], hold: true},
        {part: 'The view', id: 'view.right', label: 'Move right', keys: ['ArrowRight'], hold: true},
        {part: 'The view', id: 'view.raise', label: 'Raise the camera', keys: ['PageUp'], hold: true},
        {part: 'The view', id: 'view.lower', label: 'Lower the camera', keys: ['PageDown'], hold: true},
        {part: 'The view', id: 'view.all', label: 'All of the map', keys: ['Home'], run: () => terrain?.terrain ? camera.reset(terrain.terrain.width - 1, terrain.terrain.height - 1) : false},
        {part: 'The view', id: 'view.game', label: 'The game\'s view of the same place', keys: ['Ctrl+Shift+C'], anywhere: true, run: () => camera.gameView()},
        {part: 'Shown over the map', id: 'grid', label: 'Grid', keys: ['G'], run: () => {
            grid = !grid
        }},
        ...TOGGLES.map(t => ({part: 'Shown over the map', id: `layer.${t.key}`, label: t.label, keys: t.keys ?? [], anywhere: true, run: () => {
            if (show.gameView && t.key in GAME_VIEW) return false
            show[t.key] = !show[t.key]
            applyShow()
        }})),
    ]
    const keys = new EditorKeys.Keys(ACTIONS, JSON.parse($('keys-state').textContent || '{}'))
    /** The keys as they are now, wherever the page says them: the tooltip of what has `data-action`, the text of what has `data-keys`. */
    function sayKeys() {
        for (const e of document.querySelectorAll('[data-action]:not(.key-row)')) {
            const said = keys.shown(e.dataset.action) + (e.dataset.also ?? '')
            if (said) e.dataset.key = said
            else delete e.dataset.key
        }
        for (const e of document.querySelectorAll('[data-keys]')) e.textContent = e.dataset.keys.split(' ').map(id => keys.shown(id) || 'no key').join(' / ')
    }
    const keyList = new EditorKeys.List($('help-changes'), keys, () => {
        sayKeys()
        vscode.postMessage({type: 'keys', keys: keys.toSetting()})
    })
    /** The controls' window's page: what does what, or the keys to change. */
    function showHelpPage(changes) {
        keyList.wait(null)
        $('help-list').hidden = changes
        $('help-changes').hidden = !changes
        $('help-controls').classList.toggle('on', !changes)
        $('help-keys').classList.toggle('on', changes)
    }
    $('help-controls').onclick = () => showHelpPage(false)
    $('help-keys').onclick = () => showHelpPage(true)
    // A map's view (the layers, the time of day), kept by the extension
    // between runs: what it was when the map was last open.
    let saved = {}
    try {
        saved = JSON.parse($('view-state').textContent || '{}') ?? {}
    } catch {
        saved = {}
    }
    const show = {pathing: false, destructableModels: true, regions: false, cameras: false, bounds: true, minimap: true, selection: false, around: true, animate: true, helpers: true, shadows: true, lamps: true, fog: false, sky: false, gameView: false, cycle: false, gameCamera: false, collisions: true, doodads: true, units: true, pickKinds: 15, groundParts: 31, typed: 'add', ...(vscode.getState()?.show ?? saved.show ?? {})}
    if (typeof saved.hours === 'number') light.hours = saved.hours
    /** Where the minimap was dragged to (its top left in the view, px), or null: the view's top left corner. */
    let minimapAt = saved.minimapAt && Number.isFinite(saved.minimapAt.x) && Number.isFinite(saved.minimapAt.y) ? saved.minimapAt : null
    /** Where the selection's window was put (as the minimap's), or null: the view's bottom left corner. */
    let selectionAt = saved.selectionAt && Number.isFinite(saved.selectionAt.x) && Number.isFinite(saved.selectionAt.y) ? saved.selectionAt : null
    /** The object editor's categories closed (`kind:group`). */
    let objectsClosed = Array.isArray(saved.objectsClosed) ? saved.objectsClosed : []
    /** How what's placed or moved meets what stands there (`pathing::Meet`): 0 not on it, 1 Shift held, 2 Collisions off. */
    const meets = shift => !show.collisions ? 2 : shift ? 1 : 0
    /** The kinds drawn, a bit each (hidden ones aren't picked). */
    const shownKinds = () => (seen().doodads === false ? 0 : 1) | (seen().destructableModels === false ? 0 : 2) | (seen().units === false ? 0 : 12)
    /** The selection's window filled, once the page has all it shows. */
    let selectionShown = () => {}
    const keepView = () => vscode.postMessage({type: 'view', view: {show, hours: light.hours, minimapAt, selectionAt, objectsClosed}})
    const toggles = $('toggles')
    /** How many things are drawn, which kinds shown: for the tests. */
    const reportDrawn = () => vscode.postMessage({type: 'drawnKinds', drawn: objects?.models.reduce((n, m) => n + (m.instances ?? 0), 0) ?? 0, doodads: show.doodads, destructables: show.destructableModels, units: show.units, pathing: show.pathing})
    function applyShow() {
        // (The destructables' pathing is the pathing's: shown with it, hidden ones' too.)
        const shown = seen()
        if (terrain) terrain.show = {pathing: shown.pathing, regions: shown.regions, destructables: true}
        terrain?.castShadows(!!shown.destructableModels, !!shown.units)
        if (objects) {
            if (objects.setHidden(15 & ~shownKinds())) setLamps()
            reportDrawn()
            objects.animate = shown.animate
            objects.helpers = shown.helpers
            objects.plain = !!show.gameView
        }
        camera.game = !!show.gameCamera
        $('minimap').hidden = !show.minimap
        placeMinimap()
        $('thing-popup').hidden = !show.selection
        selectionShown()
        for (const b of toggles.children) {
            b.classList.toggle('on', !!shown[b.dataset.show])
            b.disabled = !!show.gameView && b.dataset.show in GAME_VIEW
        }
        vscode.setState({...(vscode.getState() ?? {}), show})
        keepView()
    }
    for (const t of TOGGLES) {
        const b = document.createElement('button')
        b.className = 'toggle'
        b.dataset.show = t.key
        b.dataset.tip = t.label
        b.dataset.action = `layer.${t.key}`
        if (t.title) b.dataset.more = t.title
        b.setAttribute('aria-label', t.label)
        b.innerHTML = `<i class="fa-solid fa-${t.icon}"></i>`
        b.onclick = () => {
            show[t.key] = !show[t.key]
            applyShow()
        }
        toggles.append(b)
    }
    applyShow()

    // The bar's buttons' tooltips (`data-tip`, `data-key`, `data-more`):
    // the extension's kit (`webview/kit.js`).

    // The controls, in a window of their own.
    function showHelp(open) {
        $('help').hidden = !open
        keyList.wait(null)
        $('help-open').classList.toggle('on', open)
        if (open) $('help-close').focus()
        vscode.postMessage({type: 'help', open})
    }
    $('help-open').onclick = () => showHelp($('help').hidden)
    $('help-close').onclick = () => showHelp(false)
    $('donate').onclick = () => vscode.postMessage({type: 'donate'})
    $('help').addEventListener('mousedown', e => { if (e.target === $('help')) showHelp(false) })

    // The page's size: the view's drawing buffer follows it at once (not
    // on the next frame), the minimap kept to a part of the view.
    function fit() {
        const dpr = window.devicePixelRatio || 1
        const w = Math.max(1, Math.round(canvas.clientWidth * dpr))
        const h = Math.max(1, Math.round(canvas.clientHeight * dpr))
        if (canvas.width !== w || canvas.height !== h) {
            canvas.width = w
            canvas.height = h
            draw(performance.now())
        }
        placeMinimap()
    }
    new ResizeObserver(fit).observe(canvas)

    // The minimap: the terrain from above (north up), what's placed on
    // it, the camera's place; a click there moves the camera.
    const minimap = $('minimap')
    let minimapImage = null
    function drawMinimap() {
        if (!minimapImage || minimap.hidden) return
        const c = minimap.getContext('2d')
        c.putImageData(minimapImage, 0, 0)
        const [x, y] = camera.position
        c.strokeStyle = '#fff'
        c.lineWidth = Math.max(1, minimap.width / 160)
        const r = Math.max(2, camera.distance * 0.6)
        c.strokeRect(x - r, minimap.height - 1 - y - r * 0.6, r * 2, r * 1.2)
    }
    // The left button, pressed and held, moves the camera where it is;
    // the right one drags the minimap about the view (where it's left is
    // kept with the map's view).
    let minimapHeld = null
    function steerFromMinimap(e) {
        const b = minimap.getBoundingClientRect()
        const x = Math.max(0, Math.min(minimap.width - 1, (e.clientX - b.left) / b.width * minimap.width))
        const y = Math.max(0, Math.min(minimap.height - 1, minimap.height - 1 - (e.clientY - b.top) / b.height * minimap.height))
        camera.position = [x, y, camera.heightAt(x, y)]
        camera.pinned = false
    }
    minimap.addEventListener('contextmenu', e => e.preventDefault())
    minimap.addEventListener('pointerdown', e => {
        if (e.button !== 0 && e.button !== 2) return
        e.preventDefault()
        // (Held outside it too; a pointer the browser doesn't know, the tests', can't be.)
        try {
            minimap.setPointerCapture(e.pointerId)
        } catch {}
        if (e.button === 0) {
            minimapHeld = {steer: true}
            steerFromMinimap(e)
        } else {
            minimapHeld = {steer: false, dx: e.clientX - minimap.offsetLeft, dy: e.clientY - minimap.offsetTop}
            minimap.classList.add('moving')
        }
    })
    minimap.addEventListener('pointermove', e => {
        if (!minimapHeld) return
        // Let go where it wasn't seen.
        if (!(e.buttons & (minimapHeld.steer ? 1 : 2))) return letMinimapGo()
        if (minimapHeld.steer) steerFromMinimap(e)
        else {
            minimapAt = {x: e.clientX - minimapHeld.dx, y: e.clientY - minimapHeld.dy}
            placeMinimap()
        }
    })
    const letMinimapGo = () => {
        if (!minimapHeld) return
        if (!minimapHeld.steer) {
            minimap.classList.remove('moving')
            keepView()
        }
        minimapHeld = null
    }
    minimap.addEventListener('pointerup', letMinimapGo)
    minimap.addEventListener('pointercancel', letMinimapGo)
    minimap.addEventListener('lostpointercapture', letMinimapGo)
    window.addEventListener('pointerup', letMinimapGo)

    /** The minimap where it was dragged to (the view's top left at first), kept inside the view. */
    function placeMinimap() {
        const m = $('minimap')
        const stage = m.parentElement
        if (!stage || m.hidden) return
        const pad = 12
        const at = minimapAt ?? {x: pad, y: pad}
        const x = Math.max(0, Math.min(stage.clientWidth - m.offsetWidth, at.x))
        const y = Math.max(0, Math.min(stage.clientHeight - m.offsetHeight, at.y))
        m.style.left = `${Math.round(x)}px`
        m.style.top = `${Math.round(y)}px`
    }

    // The terrain palette: a tool, its brush; the editor lays it where
    // the mouse's ray meets the ground, all along its way while the left
    // button is held (`lead`).
    // The Place tool's: the kind and type picked, the player, the doodad
    // palette's Random Rotation and Random Scale (symmetric, Z only, XY
    // only: one of them at most), as World Editor's. `hidden`: the types
    // World Editor's palette hides shown too; `custom`: only the map's own.
    const placing = {kind: 2, id: '', player: 0, filter: '', rotation: false, scale: 0, hidden: false, custom: false, ...(vscode.getState()?.placing ?? {})}
    const randomByte = () => (placing.rotation ? 1 : 0) | (placing.scale << 1)
    /** The brush things are placed by, as `encode.place` takes it (the editor's `spread.rs`): one but for doodads and destructables. */
    const spread = () => ({...brush, size: brushKind() ? brush.placeSize : 1, variation: placing.kind < 2 ? placeVariation() : -1})
    /** The variation the type picked is put in, kept by type (-1: each by chance). */
    const placeVariation = () => placing.variations?.[`${placing.kind}:${placing.id}`] ?? -1
    /** The variation pointed at in the preview's row: shown, not taken. */
    var variationSeen = -1
    const keepPlacing = () => vscode.setState({...(vscode.getState() ?? {}), placing})
    // The tools: a strip of their own under the bar, the cursor first,
    // then what draws (the terrain's, the pathing's), then placing (a
    // button a kind), then the rest; World Editor's keys where it has one.
    const TERRAIN_GROUPS = {
        'terrain-height': [
            {tool: 'raise', icon: 'arrow-up', label: 'Raise'},
            {tool: 'lower', icon: 'arrow-down', label: 'Lower'},
            {tool: 'plateau', icon: 'minus', label: 'Plateau', more: 'The ground to the height where the stroke began'},
            {tool: 'smooth', icon: 'wind', label: 'Smooth'},
            {tool: 'noise', icon: 'braille', label: 'Noise'},
            {tool: 'ripple', icon: 'wave-square', label: 'Ripple'},
        ],
        'terrain-cliffs': [
            {tool: 'cliffUp', icon: 'arrow-up-wide-short', label: 'Cliff +', more: 'A cliff level up, of the cliff type picked'},
            {tool: 'cliffDown', icon: 'arrow-down-wide-short', label: 'Cliff −', more: 'A cliff level down'},
            {tool: 'ramp', icon: 'stairs', label: 'Ramp', more: 'A ramp between cliff levels'},
            {tool: 'shallowWater', icon: 'droplet', label: 'Shallow'},
            {tool: 'deepWater', icon: 'water', label: 'Deep'},
            {tool: 'water', icon: 'house-flood-water', label: 'Water', more: 'Water at the ground\'s level'},
            {tool: 'dry', icon: 'droplet-slash', label: 'Dry', more: 'The water taken away'},
        ],
        'terrain-texture': [{tool: 'texture', icon: 'fill-drip', label: 'Texture', more: 'The tileset\'s ground, a variation or at random'}],
        'terrain-other': [
            {tool: 'blight', icon: 'skull', label: 'Blight'},
            {tool: 'boundaryOn', icon: 'border-all', label: 'Boundary +', more: 'The map\'s boundary laid: no walking, no building'},
            {tool: 'boundaryOff', icon: 'border-none', label: 'Boundary −'},
        ],
        // The pathing map (war3map.wpm) by a brush, its kinds (Walk, Fly, Build) under them.
        'terrain-pathing': [
            {tool: 'pathingReplace', icon: 'right-left', label: 'Replace', more: 'The pathing: the kinds picked below laid, the others taken away'},
            {tool: 'pathingOn', icon: 'plus', label: 'Add', more: 'The kinds picked below added to the pathing'},
            {tool: 'pathingOff', icon: 'eraser', label: 'Remove', more: 'The kinds picked below taken from the pathing'},
        ],
    }
    const TOOL_STRIP = [
        [{tool: 'select', icon: 'arrow-pointer', label: 'Select', action: 'select', also: ', Esc', more: 'Pick things: a click, a box, Shift for more; drag what\'s picked'}],
        [{tool: 'terrain', icon: 'mountain', label: 'Terrain', action: 'terrain', more: 'The terrain\'s window: height, cliffs and water, blight and boundary, the pathing, textures'}],
        [
            {tool: 'place', kind: 2, icon: 'person', label: 'Units', action: 'units', more: 'Place units of the palette (start locations too), for the player picked'},
            {tool: 'place', kind: 3, icon: 'gem', label: 'Items', action: 'items', more: 'Place items'},
            {tool: 'place', kind: 0, icon: 'mountain-sun', label: 'Doodads', action: 'doodads', more: 'Place doodads: rocks, plants, buildings\' pieces'},
            {tool: 'place', kind: 1, icon: 'tree', label: 'Destructables', action: 'destructables', more: 'Place destructables: trees, gates, bridges'},
        ],
        [
            {tool: 'regions', icon: 'vector-square', label: 'Regions', action: 'regions'},
            {tool: 'cameras', icon: 'video', label: 'Cameras', action: 'cameras'},
            {tool: 'sounds', icon: 'volume-high', label: 'Sounds', action: 'sounds'},
            {tool: 'symmetry', icon: 'arrows-left-right-to-line', label: 'Symmetry', action: 'symmetry', more: 'Areas on the grid where what\'s done is done again in the mirrors'},
        ],
    ]
    const TOOL_LIST = [...TOOL_STRIP.flat(), ...Object.values(TERRAIN_GROUPS).flat()]
    /** A tool's name in the panel's head and the status bar. */
    const toolLabel = () => isPathing(brush.tool) ? 'Pathing' : brush.tool === 'place' ? ['Doodads', 'Destructables', 'Units', 'Items'][placing.kind] : TOOL_LIST.find(t => t.tool === brush.tool)?.label ?? brush.tool
    /** The terrain's tools (T takes the last of them again). */
    const TERRAIN_TOOLS = Object.values(TERRAIN_GROUPS).flat().map(t => t.tool)
    const PATHING_OPS = ['pathingReplace', 'pathingOn', 'pathingOff']
    const isPathing = tool => PATHING_OPS.includes(tool)
    /** The tools that paint nothing on the ground. */
    const NO_BRUSH = ['select', 'place', 'regions', 'symmetry', 'cameras', 'sounds']
    const savedBrush = vscode.getState()?.brush ?? {}
    const brush = {tool: 'select', size: 4, pathingSize: 3, placeSize: 1, pathingOp: 'pathingReplace', shape: 'circle', strength: 0.25, texture: '', cliff: 0, flags: 2, variation: -1, pull: true, again: false, ...savedBrush}
    if (isPathing(brush.tool)) brush.pathingOp = brush.tool
    /**
     * The one brush, by what it lays: `key` its size's own place in `brush`
     * (each keeps its size; the shape is one for all), the most of it, how
     * much a key changes it, the sizes with a button, what they are.
     */
    const BRUSHES = {
        terrain: {key: 'size', most: 32, step: 2, sizes: [1, 2, 3, 5, 8, 12], tip: 'Size', more: 'Across, in cells of the ground'},
        pathing: {key: 'pathingSize', most: 64, step: 2, sizes: [1, 3, 5, 7, 9, 11], tip: 'Size', more: 'Across, in pathing cells (four a cell of the ground)'},
        place: {key: 'placeSize', most: 8, step: 1, sizes: [1, 2, 3, 4, 5, 6, 7, 8], tip: 'How many', more: 'World Editor\'s 1, 2, 3, 5, 8 and those between: rows of the type picked, each its own size from the next'},
    }
    /** What the tool picked lays by the brush (of `BRUSHES`), or null. */
    const brushKind = () => isPathing(brush.tool) ? BRUSHES.pathing : TERRAIN_TOOLS.includes(brush.tool) ? BRUSHES.terrain : brush.tool === 'place' && placing.kind < 2 ? BRUSHES.place : null
    // The drawn shape: n by n cells, rows from the south (a circle at first).
    if (!brush.mask || !(brush.mask.n >= 1 && brush.mask.n <= 16) || brush.mask.cells?.length !== brush.mask.n ** 2) {
        const n = 8
        brush.mask = {n, cells: Array.from({length: n * n}, (_, i) => Math.hypot(i % n - (n - 1) / 2, Math.floor(i / n) - (n - 1) / 2) <= n / 2 ? 1 : 0)}
    }
    const wireBrush = () => ({...brush, size: isPathing(brush.tool) ? brush.pathingSize / 4 : brush.size})
    // The pathing grid last sent (for the status bar and the tests).
    let lastPathing = null
    /** The tools that set a variation, and how many each has: the ground's 18, a cliff's 8. */
    const variations = tool => tool === 'texture' ? 18 : ['cliffUp', 'cliffDown', 'shallowWater', 'deepWater'].includes(tool) ? 8 : 0
    /** The palette's grounds by id (their variations' pictures). */
    let paletteGrounds = new Map()
    /** Its cliff types, in the terrain's order (theirs too). */
    let paletteCliffs = []
    /** A picture (RGBA) on a canvas. */
    const iconCanvas = icon => {
        const c = document.createElement('canvas')
        c.width = icon.width
        c.height = icon.height
        c.getContext('2d').putImageData(new ImageData(new Uint8ClampedArray(icon.rgba.buffer, icon.rgba.byteOffset, icon.rgba.byteLength), icon.width, icon.height), 0, 0)
        return c
    }
    // The variations a square each, Random first: the ground's under the
    // textures (each its cell of the texture), a cliff's under the cliff types.
    function showVariations() {
        const n = variations(brush.tool)
        if (n && brush.variation >= n) brush.variation = -1
        const ground = brush.tool === 'texture' ? paletteGrounds.get(brush.texture) : paletteCliffs[Math.min(brush.cliff, paletteCliffs.length - 1)]
        $('cliff-pull-row').hidden = !n || brush.tool === 'texture'
        $('cliff-pull').checked = brush.pull
        // (A variation picked is laid everywhere as it is.)
        $('texture-again-row').hidden = brush.tool !== 'texture'
        $('texture-again').checked = brush.again
        $('texture-again').disabled = brush.variation >= 0
        for (const [id, on] of [['texture-variations', brush.tool === 'texture'], ['cliff-variations', n > 0 && brush.tool !== 'texture']]) {
            const box = $(id)
            box.hidden = !on
            if (!on) continue
            const key = `${n} ${ground?.id ?? ''} ${ground?.variations?.length ?? 0}`
            if (box.dataset.key !== key) {
                box.dataset.key = key
                box.replaceChildren(...[-1, ...Array.from({length: n}, (_, i) => i)].map(v => {
                    const b = document.createElement('button')
                    b.type = 'button'
                    b.className = 'variation'
                    b.dataset.variation = v
                    b.dataset.tip = v < 0 ? 'Random' : `Variation ${v}`
                    const icon = v >= 0 && ground?.variations?.[v]
                    if (v < 0) b.innerHTML = '<i class="fa-solid fa-shuffle"></i>'
                    else if (icon?.width) b.append(iconCanvas(icon))
                    else b.textContent = String(v)
                    b.onclick = () => {
                        brush.variation = v
                        keep()
                        showTools()
                    }
                    return b
                }))
            }
            for (const b of box.children) b.classList.toggle('on', Number(b.dataset.variation) === brush.variation)
        }
    }
    // The brush's window, its own: at the right, or left of the window that's
    // there (the tools', the map's, the history), however wide that is.
    const BESIDE = ['tools', 'map-panel', 'history']
    function showBrushWindow() {
        const box = $('brush-window')
        const on = show.brushWindow ?? !tools.hidden
        box.hidden = !on
        if (on) {
            const stage = box.parentElement.getBoundingClientRect()
            const lefts = BESIDE.map($).filter(w => !w.hidden).map(w => w.getBoundingClientRect().left)
            const right = lefts.length ? stage.right - Math.min(...lefts) + 8 : 12
            box.style.right = `${Math.max(0, Math.min(right, stage.width - box.offsetWidth))}px`
        }
        $('brush-open')?.classList.toggle('on', on)
        showPreviewWindow()
    }
    // What's to be placed, turning: under the brush's window, or beside it
    // when there's no room.
    function showPreviewWindow() {
        // (Not before the page's state is all declared.)
        if (!usedByReady) return
        const box = $('preview-window')
        box.hidden = !(placeGhost && brush.tool === 'place' && !tools.hidden)
        if (box.hidden) return
        $('preview-name').textContent = objectEntries.find(e => e.kind === placing.kind && e.id === placing.id)?.name ?? placing.id
        const stage = box.parentElement.getBoundingClientRect()
        const b = $('brush-window')
        const over = b.hidden ? null : b.getBoundingClientRect()
        const under = over && over.bottom + 8 + box.offsetHeight <= stage.bottom
        const right = stage.right - (over ? under ? over.right : over.left - 8 : tools.getBoundingClientRect().left - 8)
        box.style.top = `${under ? over.bottom - stage.top + 8 : 12}px`
        box.style.right = `${Math.max(0, Math.min(right, stage.width - box.offsetWidth))}px`
    }
    /** The model looked at now: the object editor's window of them, else what's to be placed ({canvas, model, floats}). */
    function looked() {
        const file = objectsPanel.isOpen ? objectsPanel.looked : null
        if (file) return file.model >= 0 ? file : null
        return placeGhost && !$('preview-window').hidden ? {canvas: $('preview'), model: placeGhost.model, floats: placeGhost.floats} : null
    }
    const keep = () => vscode.setState({...(vscode.getState() ?? {}), brush})
    const tools = $('tools')
    function showTools() {
        const pathing = isPathing(brush.tool)
        for (const b of document.querySelectorAll('#tool-strip [data-tool], #terrain-panel [data-tool]')) {
            const t = b.dataset.tool
            b.classList.toggle('on', t === 'terrain' ? TERRAIN_TOOLS.includes(brush.tool) : t === brush.tool && (b.dataset.kind === undefined || Number(b.dataset.kind) === placing.kind))
        }
        const terrainTool = TERRAIN_TOOLS.includes(brush.tool)
        $('terrain-panel').hidden = !terrainTool
        tools.classList.toggle('wide', terrainTool)
        if (TERRAIN_TOOLS.includes(brush.tool)) brush.terrain = brush.tool
        $('tools-head').textContent = toolLabel()
        showBrushes()
        if (brush.tool !== 'place') terrain?.setSpot(null)
        if (brush.tool !== 'select') dropStamp()
        // (Not before the page's state is all declared.)
        if (usedByReady) askGhost()
        $('textures').hidden = brush.tool !== 'texture'
        $('cliff-types').hidden = !brush.tool.startsWith('cliff')
        showVariations()
        $('objects-palette').hidden = brush.tool !== 'place'
        $('pathing-flags').hidden = !pathing
        const lays = brushKind()
        $('brush-settings').hidden = !lays
        $('brush-none').hidden = !!lays
        $('brush-none').textContent = brush.tool === 'place' ? 'Units and items are placed one at a time' : 'The tool picked lays no brush'
        if (lays) showSize(lays)
        showBrushWindow()
        $('region-panel').hidden = brush.tool !== 'regions'
        $('symmetry-panel').hidden = brush.tool !== 'symmetry'
        $('camera-panel').hidden = brush.tool !== 'cameras'
        $('thing-panel').hidden = brush.tool !== 'select'
        $('sound-panel').hidden = brush.tool !== 'sounds'
        // (What's picked: in its window.)
        ;(brush.tool === 'select' ? $('thing-popup-used') : tools).append($('used-by'))
        // (Not before the page's state is all declared: its first showing.)
        if (usedByReady) {
            refreshUsedBy()
            showArea()
        }
        for (const b of $('brush-shapes').children) b.classList.toggle('on', b.dataset.shape === brush.shape)
        $('strength-label').hidden = lays !== BRUSHES.terrain || ['ramp', 'cliffUp', 'cliffDown', 'shallowWater', 'deepWater', 'blight', 'boundaryOn', 'boundaryOff'].includes(brush.tool)
        for (const b of $('pathing-flags').querySelectorAll('[data-flag]')) b.classList.toggle('on', (brush.flags & Number(b.dataset.flag)) !== 0)
        $('mask-panel').hidden = brush.shape !== 'mask'
        if (!$('mask-panel').hidden) drawMask()
        terrain?.setMask(brush.mask.n, brush.mask.cells)
        // A tool of a layer shows the layer (placing, its kind's things).
        const placedLayer = ['doodads', 'destructableModels', 'units', 'units'][placing.kind]
        if (brush.tool === 'place' && !seen()[placedLayer]) {
            show[placedLayer] = true
            applyShow()
        }
        if ((pathing && !seen().pathing) || (brush.tool === 'regions' && !seen().regions) || (brush.tool === 'cameras' && !seen().cameras)) {
            show.gameView = false
            if (pathing) show.pathing = true
            else if (brush.tool === 'regions') show.regions = true
            else show.cameras = true
            applyShow()
        }
        for (const b of $('textures').children) b.classList.toggle('on', b.dataset.id === brush.texture)
        $('strength-value').textContent = brush.strength.toFixed(2)
        canvas.style.cursor = brush.tool === 'select' ? '' : 'crosshair'
        if (NO_BRUSH.includes(brush.tool) && terrain) {
            terrain.brush = [0, 0, 0, 0]
            terrain.pathingBrush = [0, 0, 0, 0]
        } else if (terrain) {
            if (pathing) terrain.brush = [0, 0, 0, 0]
            else terrain.pathingBrush = [0, 0, 0, 0]
        }
        // What's shown, for the tests: the windows, the variations' squares (with a picture).
        const squares = [...document.querySelectorAll('.variations:not([hidden]) .variation')]
        vscode.postMessage({type: 'tool', tool: brush.tool, kind: placing.kind, size: lays ? brush[lays.key] : 0, shape: brush.shape, palette: !tools.hidden, terrainWindow: !$('terrain-panel').hidden,
            brushWindow: !$('brush-window').hidden, beside: !$('brush-window').hidden && $('brush-window').getBoundingClientRect().right <= tools.getBoundingClientRect().left, variations: squares.length, pictures: squares.filter(b => b.querySelector('canvas')).length, variation: brush.variation, pull: brush.pull, brushRight: $('brush-window').getBoundingClientRect().right})
    }
    /** A tool picked (a place tool's `kind` with it): its panel shown, but Select's. */
    function pickTool(tool, kind) {
        if (tool === 'terrain') tool = brush.terrain || 'texture'
        brush.tool = tool === 'pathing' ? (brush.pathingOp || 'pathingReplace') : tool
        if (isPathing(brush.tool)) brush.pathingOp = brush.tool
        if (kind !== undefined) {
            placing.kind = kind
            keepPlacing()
            showObjectList()
        }
        keep()
        if (tool !== 'select' && !toolsPanel.isOpen) toggle(toolsPanel)
        showTools()
    }
    for (const group of TOOL_STRIP) {
        const g = document.createElement('span')
        g.className = 'group'
        for (const t of group) {
            const b = document.createElement('button')
            b.className = 'toggle'
            b.dataset.tool = t.tool
            if (t.kind !== undefined) b.dataset.kind = t.kind
            b.dataset.tip = t.label
            b.dataset.action = `tool.${t.action}`
            if (t.also) b.dataset.also = t.also
            if (t.more) b.dataset.more = t.more
            b.setAttribute('aria-label', t.label)
            b.innerHTML = `<i class="fa-solid fa-${t.icon}"></i>`
            b.onclick = () => pickTool(t.tool, t.kind)
            g.append(b)
        }
        $('tool-strip').append(g)
    }
    // The brush's window by the button after Select's: its size, shape,
    // strength, the shape drawn, the brushes saved.
    {
        const b = document.createElement('button')
        b.className = 'toggle'
        b.id = 'brush-open'
        b.dataset.action = 'window.brush'
        b.dataset.tip = 'Brush'
        b.dataset.more = 'The brush\'s window, left of the window open: its size, shape and strength, a shape drawn by cells, the brushes saved'
        b.setAttribute('aria-label', 'Brush')
        b.innerHTML = '<i class="fa-solid fa-paintbrush"></i>'
        b.onclick = () => {
            const open = !$('brush-window').hidden
            show.brushWindow = !open
            keepView()
            showTools()
        }
        $('tool-strip').querySelector('[data-tool="select"]').after(b)
    }
    // The terrain's window, as World Editor's palette: its tools by part, each an icon and its name.
    for (const [id, list] of Object.entries(TERRAIN_GROUPS)) {
        for (const t of list) {
            const b = document.createElement('button')
            b.type = 'button'
            b.className = 'terrain-tool'
            b.dataset.tool = t.tool
            b.dataset.tip = t.label
            if (t.more) b.dataset.more = t.more
            b.innerHTML = `<i class="fa-solid fa-${t.icon}"></i><span>${t.label}</span>`
            b.onclick = () => pickTool(t.tool)
            $(id).append(b)
        }
    }
    // The brush: a size by its button, its number or the slider; a shape by its button.
    function brushChanged() {
        keep()
        showTools()
        refreshBrushOverlay()
        if (brushKind() === BRUSHES.place) askSpot({clientX: mouse.x, clientY: mouse.y, shiftKey: false})
    }
    function setSize(n) {
        const lays = brushKind()
        if (!lays || !Number.isFinite(n)) return
        brush[lays.key] = Math.max(1, Math.min(lays.most, Math.round(n)))
        brushChanged()
    }
    /** The size's buttons, number and slider, as what's laid (`lays`, of `BRUSHES`) has them. */
    function showSize(lays) {
        const box = $('brush-sizes')
        if (box.dataset.key !== lays.key) {
            box.dataset.key = lays.key
            box.dataset.tip = lays.tip
            box.dataset.more = lays.more
            box.replaceChildren(...lays.sizes.map(n => {
                const b = document.createElement('button')
                b.type = 'button'
                b.dataset.size = n
                b.textContent = n
                b.onclick = () => setSize(n)
                return b
            }))
            $('size').max = $('size-num').max = lays.most
        }
        const size = brush[lays.key]
        for (const b of box.children) b.classList.toggle('on', Number(b.dataset.size) === size)
        $('size').value = String(size)
        if (document.activeElement !== $('size-num')) $('size-num').value = String(size)
    }
    $('size').oninput = () => setSize(Number($('size').value))
    $('size-num').oninput = () => { if ($('size-num').value !== '') setSize(Number($('size-num').value)) }
    $('size-num').onchange = () => { $('size-num').value = String(brush[brushKind().key]) }
    for (const b of $('brush-shapes').children) {
        b.onclick = () => {
            brush.shape = b.dataset.shape
            brushChanged()
        }
    }
    // The drawn shape's grid: a click or drag paints (on a painted cell,
    // clears), north up; its size 1 to 16 cells across, stretched over the brush.
    $('mask-n').replaceChildren(...Array.from({length: 16}, (_, i) => Object.assign(document.createElement('option'), {value: i + 1, textContent: `${i + 1} × ${i + 1}`})))
    function drawMask() {
        const c = $('mask-grid')
        const g = c.getContext('2d')
        const {n, cells} = brush.mask
        const k = c.width / n
        $('mask-n').value = String(n)
        g.fillStyle = '#1e1e1e'
        g.fillRect(0, 0, c.width, c.height)
        for (let y = 0; y < n; y++) {
            for (let x = 0; x < n; x++) {
                if (cells[y * n + x]) {
                    g.fillStyle = '#3aa0d8'
                    g.fillRect(x * k + 1, (n - 1 - y) * k + 1, k - 2, k - 2)
                }
            }
        }
        g.strokeStyle = 'rgba(255,255,255,.15)'
        for (let i = 0; i <= n; i++) {
            g.beginPath(); g.moveTo(i * k, 0); g.lineTo(i * k, c.height); g.stroke()
            g.beginPath(); g.moveTo(0, i * k); g.lineTo(c.width, i * k); g.stroke()
        }
    }
    let maskPaint = null
    let maskLast = null
    const maskAt = e => {
        const r = $('mask-grid').getBoundingClientRect()
        const n = brush.mask.n
        return [(e.clientX - r.left) / r.width * n, n - (e.clientY - r.top) / r.height * n]
    }
    // The cells under the way from a to b (however quick the mouse went).
    const maskLine = (a, b) => {
        const n = brush.mask.n
        const steps = Math.max(1, Math.ceil(Math.hypot(b[0] - a[0], b[1] - a[1]) * 4))
        let changed = false
        for (let k = 0; k <= steps; k++) {
            const x = Math.floor(a[0] + (b[0] - a[0]) * k / steps)
            const y = Math.floor(a[1] + (b[1] - a[1]) * k / steps)
            if (x < 0 || y < 0 || x >= n || y >= n || brush.mask.cells[y * n + x] === maskPaint) continue
            brush.mask.cells[y * n + x] = maskPaint
            changed = true
        }
        if (changed) brushChanged()
    }
    $('mask-grid').addEventListener('mousedown', e => {
        const p = maskAt(e)
        const n = brush.mask.n
        const [x, y] = p.map(Math.floor)
        if (x < 0 || y < 0 || x >= n || y >= n) return
        maskPaint = brush.mask.cells[y * n + x] ? 0 : 1
        maskLast = p
        maskLine(p, p)
    })
    $('mask-grid').addEventListener('mousemove', e => {
        if (maskPaint === null || !(e.buttons & 1)) return
        const p = maskAt(e)
        maskLine(maskLast, p)
        maskLast = p
    })
    window.addEventListener('mouseup', () => { maskPaint = null })
    $('mask-n').onchange = () => {
        // Resized: what was drawn kept where it fits (from the south-west).
        const {n: was, cells} = brush.mask
        const n = Number($('mask-n').value)
        brush.mask = {n, cells: Array.from({length: n * n}, (_, i) => (i % n < was && Math.floor(i / n) < was) ? cells[Math.floor(i / n) * was + i % n] : 0)}
        brushChanged()
    }
    $('mask-clear').onclick = () => { brush.mask.cells.fill(0); brushChanged() }
    $('mask-fill').onclick = () => { brush.mask.cells.fill(1); brushChanged() }
    $('mask-invert').onclick = () => { brush.mask.cells = brush.mask.cells.map(v => v ? 0 : 1); brushChanged() }
    /** A drawn shape as brushes.bni keeps it: rows, the north first, # on, / between. */
    const maskText = m => Array.from({length: m.n}, (_, k) => Array.from({length: m.n}, (_, x) => m.cells[(m.n - 1 - k) * m.n + x] ? '#' : '.').join('')).join('/')
    const maskFrom = t => {
        const rows = String(t).split('/')
        const n = Math.min(16, Math.max(rows.length, ...rows.map(r => r.length)))
        const cells = new Array(n * n).fill(0)
        rows.slice(0, n).forEach((r, k) => [...r].slice(0, n).forEach((ch, x) => { if (ch === '#') cells[(n - 1 - k) * n + x] = 1 }))
        return {n, cells}
    }
    // The brushes saved (`brushes.bni` beside wc3.bni): each a button on
    // the strip (1 to 9 its key) and a row of the panel's list.
    let savedBrushes = []
    const brushChips = Object.assign(document.createElement('span'), {className: 'group brush-chips', id: 'brush-chips'})
    $('tool-strip').append(brushChips)
    /** The tool's names in brushes.bni: the `brush` command's. */
    const SNAKE = {cliffUp: 'cliff_up', cliffDown: 'cliff_down', shallowWater: 'shallow_water', deepWater: 'deep_water', boundaryOn: 'boundary_on', boundaryOff: 'boundary_off'}
    const CAMEL = Object.fromEntries(Object.entries(SNAKE).map(([k, v]) => [v, k]))
    const PLACE_KINDS = ['doodad', 'destructable', 'unit', 'item']
    const PATHING_NAMES = {pathingReplace: 'replace', pathingOn: 'add', pathingOff: 'remove'}
    /** What the tool picked has to keep: its settings, or null (Select, Regions …: nothing). */
    function brushFields() {
        const t = brush.tool
        const drawn = brush.shape === 'mask' ? [['mask', maskText(brush.mask)]] : []
        if (isPathing(t)) return [['tool', 'pathing'], ['op', PATHING_NAMES[t]], ['flags', brush.flags], ['size', brush.pathingSize], ['shape', brush.shape], ...drawn]
        if (t === 'place') {
            if (!placing.id) return null
            const f = [['tool', 'place'], ['kind', PLACE_KINDS[placing.kind]], ['id', placing.id]]
            if (placing.kind === 2) f.push(['player', placing.player])
            if (placing.kind < 2) f.push(['rotation', placing.rotation ? 1 : 0], ['scale', placing.scale], ['size', brush.placeSize], ['shape', brush.shape], ...drawn, ...(placeVariation() >= 0 ? [['variation', placeVariation()]] : []))
            return f
        }
        if (!TERRAIN_TOOLS.includes(t)) return null
        const f = [['tool', SNAKE[t] ?? t], ['size', brush.size], ['shape', brush.shape], ...drawn]
        if (!$('strength-label').hidden) f.push(['strength', brush.strength])
        if (t === 'texture') f.push(['texture', brush.texture])
        if (t.startsWith('cliff')) f.push(['cliff', brush.cliff])
        if (variations(t)) f.push(['variation', brush.variation])
        if (t === 'texture') f.push(['again', brush.again ? 1 : 0])
        if (variations(t) === 8) f.push(['pull', brush.pull ? 1 : 0])
        return f
    }
    /** A name for what's picked: the tool, the type or texture, the size. */
    function brushName() {
        if (brush.tool === 'place') return objectEntries.find(e => e.kind === placing.kind && e.id === placing.id)?.name ?? placing.id
        const texture = brush.tool === 'texture' ? ($('textures').querySelector(`[data-id="${brush.texture}"]`)?.dataset.name ?? brush.texture) : ''
        return `${texture || toolLabel()} ${brush[brushKind().key]}`
    }
    /** A brush saved taken: its tool and settings, as they were. */
    function useBrush(i) {
        const b = savedBrushes[i]
        if (!b) return
        const f = Object.fromEntries(b.fields)
        const n = (k, d) => Number.isFinite(Number(f[k])) && f[k] !== '' ? Number(f[k]) : d
        if (f.mask) brush.mask = maskFrom(f.mask)
        if (f.tool === 'place') {
            const kind = PLACE_KINDS.indexOf(f.kind)
            if (kind < 0) return
            Object.assign(placing, {kind, id: f.id ?? '', player: n('player', placing.player), rotation: n('rotation', 0) === 1, scale: n('scale', 0), filter: '', custom: false})
            if (kind < 2) placing.variations = {...placing.variations, [`${kind}:${placing.id}`]: n('variation', -1)}
            $('object-search').value = ''
            $('object-player').value = String(placing.player)
            keepPlacing()
            showObjectList()
            brush.tool = 'place'
            if (kind < 2) Object.assign(brush, {placeSize: Math.max(1, Math.min(BRUSHES.place.most, n('size', 1))), shape: f.shape ?? brush.shape})
        } else if (f.tool === 'pathing') {
            brush.tool = brush.pathingOp = Object.keys(PATHING_NAMES).find(k => PATHING_NAMES[k] === f.op) ?? 'pathingReplace'
            Object.assign(brush, {flags: n('flags', brush.flags), pathingSize: n('size', brush.pathingSize), shape: f.shape ?? brush.shape})
        } else {
            const tool = CAMEL[f.tool] ?? f.tool
            if (!TERRAIN_TOOLS.includes(tool)) return
            Object.assign(brush, {tool, size: n('size', brush.size), shape: f.shape ?? brush.shape, strength: n('strength', brush.strength), cliff: n('cliff', brush.cliff), variation: n('variation', -1), pull: n('pull', 1) !== 0, again: n('again', 0) === 1})
            if (f.texture) brush.texture = f.texture
            $('strength').value = String(brush.strength)
            $('cliff-types').value = String(brush.cliff)
        }
        keep()
        if (!toolsPanel.isOpen) toggle(toolsPanel)
        showTools()
        $('status').textContent = `Brush ${b.name}: ${b.fields.map(([k, v]) => `${k} ${v}`).join(', ')}`
    }
    /** The brushes saved, on the strip and in the panel's list. */
    function showBrushes() {
        const fields = brushFields()
        $('brush-save').disabled = !fields
        $('brush-save').dataset.more = fields ? `Kept as a brush: ${fields.map(([k, v]) => `${k} ${v}`).join(', ')}` : 'Select, Regions, Cameras, Sounds, Symmetry keep nothing; placing, a type picked first'
        const same = fields && savedBrushes.findIndex(b => JSON.stringify(b.fields) === JSON.stringify(fields.map(([k, v]) => [k, String(v)])))
        brushChips.replaceChildren(...savedBrushes.map((b, i) => {
            const c = document.createElement('button')
            c.className = 'toggle brush-chip'
            c.classList.toggle('on', i === same)
            c.dataset.brush = i
            c.dataset.tip = b.name
            if (i < 9) {
                c.dataset.action = `brush.saved${i + 1}`
                if (keys.shown(c.dataset.action)) c.dataset.key = keys.shown(c.dataset.action)
            }
            c.dataset.more = b.fields.map(([k, v]) => `${k} ${v}`).join(', ')
            const icon = (Object.fromEntries(b.fields).tool === 'place' ? TOOL_LIST.find(t => t.kind === PLACE_KINDS.indexOf(Object.fromEntries(b.fields).kind)) : TOOL_LIST.find(t => t.tool === (CAMEL[Object.fromEntries(b.fields).tool] ?? Object.fromEntries(b.fields).tool)))?.icon ?? 'paintbrush'
            c.innerHTML = `<i class="fa-solid fa-${icon}"></i><span>${i < 9 ? i + 1 : ''}</span>`
            c.onclick = () => useBrush(i)
            return c
        }))
        brushChips.style.display = savedBrushes.length ? '' : 'none'
        const list = $('brush-list')
        list.replaceChildren(...savedBrushes.map((b, i) => {
            const row = document.createElement('div')
            row.className = 'group-row'
            row.classList.toggle('on', i === same)
            const name = document.createElement('button')
            name.type = 'button'
            name.className = 'group-select'
            name.textContent = b.name
            if (i < 9) name.append(Object.assign(document.createElement('span'), {className: 'group-count', textContent: String(i + 1)}))
            name.title = 'Take it (its number key too); double click: rename'
            name.onclick = () => useBrush(i)
            name.ondblclick = () => {
                const input = Object.assign(document.createElement('input'), {type: 'text', value: b.name, className: 'group-name-input'})
                const done = ok => {
                    if (ok && input.value.trim() && input.value !== b.name) send(encode.brushEdit(1, i, input.value, b.fields))
                    else showBrushes()
                }
                input.onkeydown = e => {
                    e.stopPropagation()
                    if (e.key === 'Enter') done(true)
                    else if (e.key === 'Escape') done(false)
                }
                input.onblur = () => done(true)
                name.replaceWith(input)
                input.focus()
                input.select()
            }
            const button = (icon, tip, run) => {
                const x = document.createElement('button')
                x.type = 'button'
                x.className = 'group-op'
                x.dataset.tip = tip
                x.innerHTML = `<i class="fa-solid fa-${icon}"></i>`
                x.onclick = run
                return x
            }
            const set = button('floppy-disk', 'Set to what\'s picked now', () => { if (fields) send(encode.brushEdit(1, i, b.name, fields)) })
            set.disabled = !fields
            const del = button('trash', 'Delete (click twice)', () => {
                if (del.classList.contains('on')) send(encode.brushEdit(2, i, '', []))
                else {
                    del.classList.add('on')
                    del.dataset.tip = 'Click again: delete'
                }
            })
            row.append(name, set, button('arrow-up', 'Up', () => send(encode.brushEdit(3, i, '', []))), button('arrow-down', 'Down', () => send(encode.brushEdit(4, i, '', []))), del)
            return row
        }))
        $('brush-hint').textContent = savedBrushes.length ? '' : 'None: set a tool up, then Save brush'
    }
    const saveBrush = () => {
        const fields = brushFields()
        if (fields) send(encode.brushEdit(0, 0, brushName(), fields))
    }
    $('brush-save').onclick = saveBrush
    $('brush-close').onclick = () => {
        show.brushWindow = false
        keepView()
        showTools()
    }
    $('strength').value = brush.strength
    $('strength').oninput = () => {
        brush.strength = Number($('strength').value)
        keep()
        showTools()
    }
    $('cliff-types').onchange = () => {
        brush.cliff = Number($('cliff-types').value)
        keep()
        showTools()
    }
    $('cliff-pull').onchange = () => {
        brush.pull = $('cliff-pull').checked
        keep()
        showTools()
    }
    $('texture-again').onchange = () => {
        brush.again = $('texture-again').checked
        keep()
        showTools()
    }
    for (const b of $('pathing-flags').querySelectorAll('[data-flag]')) {
        b.onclick = () => {
            const bit = Number(b.dataset.flag)
            brush.flags = (brush.flags & bit) ? (brush.flags & ~bit) : (brush.flags | bit)
            keep()
            showTools()
        }
    }
    $('pathing-import').onclick = () => vscode.postMessage({type: 'pathingFile', action: 'import'})
    $('pathing-export').onclick = () => vscode.postMessage({type: 'pathingFile', action: 'export'})
    $('undo').onclick = () => send(encode.undo())

    // The history: every step undo goes back through (the next first),
    // and redo's above them, greyed; a click on one goes back to before
    // it, or forward again through it.
    let history = {undo: [], redo: []}
    function showHistory() {
        const open = !$('history').hidden
        $('history-open').classList.toggle('on', open)
        if (!open) return
        const row = (label, cls, click, tip) => {
            const b = el('button', {className: `history-step ${cls}`, textContent: label, title: tip})
            b.onclick = click
            return b
        }
        const redo = history.redo.map((label, i) => row(label, 'redone', () => send(encode.historyGo(true, i + 1)), 'Redo up to here')).reverse()
        const now = el('div', {className: 'history-now', textContent: history.undo.length || history.redo.length ? 'Now' : 'Nothing done yet'})
        const undo = history.undo.map((label, i) => row(label, '', () => send(encode.historyGo(false, i + 1)), 'Undo back to before this'))
        $('history-list').replaceChildren(...redo, now, ...undo)
    }
    function toggleHistory(open = $('history').hidden) {
        $('history').hidden = !open
        showHistory()
    }
    $('history-open').onclick = () => toggleHistory()
    $('history-close').onclick = () => toggleHistory(false)
    $('redo').onclick = () => send(encode.redo())
    /** The map's files saved, and the triggers' documents (war3map.wtg, war3map.wct: VS Code's) with them. */
    function save() {
        send(encode.save())
        if (triggerEditor) vscode.postMessage({type: 'saveTriggers'})
    }
    $('save').onclick = save
    // Test Map: saved first; when the editor says so, the extension builds
    // the map and runs the game with it.
    let testing = false
    $('test-map').onclick = () => {
        testing = true
        save()
    }
    const mapPanel = new EditorMapSettings.Panel($('map-panel'), send, encode)
    // Its tech tree's and upgrades' objects named by the object editor's lists: units, items, abilities, upgrades.
    const INFO_KINDS = [0, 1, 4, 6]
    const infoPanel = new EditorMapInfo.Panel($('info-panel'), send, encode, info => vscode.postMessage({type: 'info', info}), id => {
        for (const k of INFO_KINDS) {
            const o = objectsPanel.lists.get(k)?.find(o => o.id === id)
            if (o) return o.name
        }
    })
    const constantsPanel = new EditorConstants.Panel($('constants-panel'), 0, 'Gameplay constants', send, encode, constants => vscode.postMessage({type: 'constants', book: 0, constants}))
    const skinPanel = new EditorConstants.Panel($('skin-panel'), 1, 'Game interface', send, encode, constants => vscode.postMessage({type: 'constants', book: 1, constants}))
    const openInfo = infoPanel.open.bind(infoPanel)
    infoPanel.open = () => {
        openInfo()
        for (const k of INFO_KINDS) if (!objectsPanel.lists.has(k)) send(encode.objectList(k))
    }
    // The map's triggers: the trigger editor itself (`webview/triggers.js`,
    // the code of its own tab) mounted in this panel the first time it's
    // opened, its logic the extension's (`openTriggers`, then `trg`
    // messages both ways); its state kept apart from this page's.
    let triggerEditor = null
    const triggersPanel = {
        get isOpen() {
            return !$('triggers-panel').hidden
        },
        open() {
            $('triggers-panel').hidden = false
            if (triggerEditor) return
            vscode.postMessage({type: 'openTriggers'})
            triggerEditor = TriggerEditor.mount($('trg-root'), {
                pickOnMap: type => new Promise(resolve => startMapPick(type, resolve)),
                showOnMap: name => {
                    triggersPanel.close()
                    send(encode.mapFind(name))
                },
                postMessage: m => vscode.postMessage({type: 'trg', msg: m}),
                getState: () => vscode.getState()?.triggers,
                setState: s => vscode.setState({...(vscode.getState() ?? {}), triggers: s}),
            })
        },
        close() {
            $('triggers-panel').hidden = true
        },
    }
    /**
     * What uses what's picked (a thing, a region, a camera, by its name in
     * the map's script: `ident` as World Editor makes it): the triggers
     * whose lines name it, asked of the extension (`usedBy`), a click
     * opening one in the Triggers panel.
     */
    const ident = name => {
        const out = [...new TextEncoder().encode(name)].map(b => /[A-Za-z0-9_]/.test(String.fromCharCode(b)) && b < 128 ? String.fromCharCode(b) : '_').join('')
        return !out || out.endsWith('_') ? out + 'u' : out
    }
    let usedName = null
    function usedBy(name) {
        if (name === usedName) return
        usedName = name ?? null
        $('used-by').hidden = !usedName
        $('used-by').replaceChildren()
        if (usedName) vscode.postMessage({type: 'usedBy', name: usedName})
    }
    function showUsedBy(msg) {
        if (msg.name !== usedName) return
        const head = Object.assign(document.createElement('div'), {className: 'used-head', textContent: msg.uses.length ? `Used by triggers (${usedName})` : `No trigger uses ${usedName}`})
        $('used-by').replaceChildren(head, ...msg.uses.map(u => {
            const row = Object.assign(document.createElement('div'), {className: 'used-row', title: u.text})
            const where = u.nth === 0 ? 'Map script' : `${u.trigger || `Trigger ${u.nth}`}${u.custom ? ' (custom text)' : ''}`
            row.append(Object.assign(document.createElement('span'), {className: 'used-trigger', textContent: where}), Object.assign(document.createElement('span'), {className: 'used-text', textContent: u.text}))
            row.onclick = () => openTrigger(u.nth)
            return row
        }))
    }
    /** What uses what the tool shown has picked. */
    // eslint-disable-next-line no-var
    var usedByReady = false
    function refreshUsedBy() {
        if (brush.tool === 'select') usedBy(thing?.texts.find(([k]) => k === 'script_name')?.[1])
        else if (brush.tool === 'regions') usedBy(selectedRegion !== null && regions[selectedRegion] ? `gg_rct_${ident(regions[selectedRegion].name)}` : undefined)
        else if (brush.tool === 'cameras') usedBy(selectedCamera !== null && cameras[selectedCamera] ? `gg_cam_${ident(cameras[selectedCamera].name)}` : undefined)
        else usedBy(undefined)
    }
    /** The Triggers panel open on trigger `nth` (from 1). */
    function openTrigger(nth) {
        if (!triggersPanel.isOpen) toggle(triggersPanel)
        vscode.postMessage({type: 'trg', msg: {type: 'pick', nth}})
    }
    // A trigger's parameter picked on the map (`pickOnMap`): the panel
    // hidden, the layer of what's picked shown, a click asks the editor
    // the script's name of what it meets (`MapName`); Esc gives it up.
    let mapPick = null
    const PICKED = {unit: 'a unit', item: 'an item', destructable: 'a destructable', rect: 'a region', camerasetup: 'a camera'}
    function startMapPick(type, resolve) {
        mapPick = {type, resolve}
        triggersPanel.close()
        if (type === 'rect' && !seen().regions) {
            show.gameView = false
            show.regions = true
            applyShow()
        }
        if (type === 'camerasetup' && !seen().cameras) {
            show.gameView = false
            show.cameras = true
            applyShow()
        }
        $('status').textContent = `Click ${PICKED[type] ?? type} on the map for the trigger (Esc: none)`
        vscode.postMessage({type: 'mapPick', mapPick: {type, waiting: true}})
    }
    function endMapPick(name) {
        const p = mapPick
        mapPick = null
        $('status').textContent = ''
        toggle(triggersPanel)
        p?.resolve(name)
        vscode.postMessage({type: 'mapPick', mapPick: {type: p?.type, name}})
    }
    /** A click on the map while picking: what it meets asked for, by its point or its camera. */
    function mapPickAt(x, y) {
        const r = canvas.getBoundingClientRect()
        const index = mapPick.type === 'camerasetup' ? cameraAt(x - r.left, y - r.top) ?? -1 : -1
        const {origin, dir} = rayAt(x, y)
        send(encode.mapName(mapPick.type, index, origin, dir, poseNow()))
    }
    /**
     * What a name of the map's script is, found (`MapFound`): the view over
     * it, it picked with its tool (a thing with Select, a region with
     * Regions, a camera with Cameras).
     */
    function showFound(msg) {
        $('status').textContent = msg.what ? `${msg.name}: ${msg.said}` : msg.said
        vscode.postMessage({type: 'mapFound', mapFound: {name: msg.name, what: msg.what, index: msg.index, said: msg.said}})
        if (!msg.what || !terrain?.terrain) return
        const offset = terrain.terrain.offset
        const [x, y] = [(msg.at[0] - offset[0]) / 128, (msg.at[1] - offset[1]) / 128]
        camera.position = [x, y, msg.what === 1 ? msg.at[2] / 128 : camera.heightAt(x, y)]
        camera.pinned = msg.what === 1
        camera.distance = Math.min(camera.distance, 16)
        brush.tool = ['select', 'select', 'regions', 'cameras'][msg.what]
        showTools()
        if (msg.what === 1) {
            selected = {file: msg.file, index: msg.index}
            const found = objects?.find(msg.file, msg.index)
            objects?.select(found ? found.model : -1, found ? found.instance : -1)
            askThing()
        } else if (msg.what === 2) {
            selectedRegion = msg.index
            showRegion()
        } else {
            pickCamera(msg.index)
        }
    }
    canvas.addEventListener('click', e => {
        if (!mapPick) return
        e.stopImmediatePropagation()
        mapPickAt(e.clientX, e.clientY)
    }, true)
    // The panel's report, or a dialog it asks for (Export…, Import…: the extension's), or a model to open.
    const objectsPanel = new EditorObjectEditor.Panel($('objects-panel'), send, encode, objects =>
        vscode.postMessage(objects.dialog ? {type: 'objectFile', action: objects.dialog, kind: objects.kind} : objects.openModel ? {type: 'openModel', name: objects.openModel} : {type: 'objects', objects}))
    objectsPanel.closed = new Set(objectsClosed)
    objectsPanel.onPreview = turnable
    objectsPanel.onFold = closed => {
        objectsClosed = closed
        keepView()
    }
    // The tools: a window of their own too.
    const toolsPanel = {
        get isOpen() {
            return !tools.hidden
        },
        open() {
            tools.hidden = false
        },
        close() {
            tools.hidden = true
        },
    }
    // The windows: one at a time, each its button on the bar (lit while
    // it's open, a second click closes it), and one close button over the
    // top right corner of the one open. However a window closes (its
    // button, the corner's, a panel closing itself), the bar follows.
    const WINDOWS = [
        [toolsPanel, 'tools-open', 'tools'],
        [mapPanel, 'map-open', 'map-panel'],
        [triggersPanel, 'triggers-open', 'triggers-panel'],
        [infoPanel, 'info-open', 'info-panel'],
        [constantsPanel, 'constants-open', 'constants-panel'],
        [skinPanel, 'skin-open', 'skin-panel'],
        [objectsPanel, 'objects-open', 'objects-panel'],
    ]
    const panels = () => WINDOWS.map(([p]) => p)
    const toggle = panel => {
        if (panel.isOpen) return panel.close()
        for (const p of panels()) if (p !== panel && p.isOpen) p.close()
        panel.open()
    }
    function showWindows() {
        showBrushWindow()
        let any = false
        for (const [p, button] of WINDOWS) {
            $(button).classList.toggle('on', p.isOpen)
            any ||= p.isOpen
        }
        $('window-close').hidden = !any
    }
    const watchWindows = new MutationObserver(showWindows)
    for (const [p, button, root] of WINDOWS) {
        $(button).onclick = () => toggle(p)
        watchWindows.observe($(root), {attributes: true, attributeFilter: ['hidden']})
    }
    $('window-close').onclick = () => {
        for (const p of panels()) if (p.isOpen) p.close()
    }
    showWindows()
    // Any of them opened, closed or of another width: the brush's moved with it.
    const watchSizes = new ResizeObserver(() => showBrushWindow())
    for (const w of [$('brush-window').parentElement, $('brush-window'), ...BESIDE.map($)]) watchSizes.observe(w)
    turnable($('preview'))
    $('reload').onclick = () => send(encode.reload())
    // The object editor's right click: the type to the Place tool, its
    // palette shown, the cursor placing it.
    objectsPanel.onPlace = (kind, id) => {
        placing.kind = [2, 3, 1, 0][kind]
        placing.id = id
        placing.filter = ''
        placing.custom = false
        placing.groups = {}
        $('object-search').value = ''
        keepPlacing()
        brush.tool = 'place'
        keep()
        if (!toolsPanel.isOpen) toggle(toolsPanel)
        showTools()
        showObjectList()
        $('object-list').querySelector('.object.on')?.scrollIntoView({block: 'nearest'})
        $('status').textContent = `Placing ${id}: click on the map (Esc: Select)`
    }
    showTools()

    function showPalette(p) {
        const list = $('textures')
        paletteGrounds = new Map(p.grounds.map(g => [g.id, g]))
        paletteCliffs = p.cliffs
        list.replaceChildren(...p.grounds.map(g => {
            const b = document.createElement('button')
            b.className = 'texture'
            b.dataset.id = g.id
            b.title = `${g.name} (${g.id})`
            b.dataset.name = g.name
            if (g.icon.width) b.append(iconCanvas(g.icon))
            else b.textContent = g.id
            b.onclick = () => {
                brush.texture = g.id
                keep()
                showTools()
            }
            return b
        }))
        if (!brush.texture && p.grounds[0]) brush.texture = p.grounds[0].id
        $('cliff-types').replaceChildren(...p.cliffs.map((c, i) => Object.assign(document.createElement('option'), {value: i, textContent: c.name})))
        $('cliff-types').value = String(Math.min(brush.cliff, Math.max(0, p.cliffs.length - 1)))
        showTools()
    }

    let stroke = null
    const rayAt = (x, y) => {
        const r = canvas.getBoundingClientRect()
        return camera.ray(((x - r.left) / r.width) * 2 - 1, 1 - ((y - r.top) / r.height) * 2, r.width / r.height)
    }
    const mouse = {x: 0, y: 0}
    /** The things picked copied (the editor keeps them) and held by the mouse as a stamp; `cut`: taken away too. */
    function copy(cut) {
        holdStamp(picks(), area && {cells: area, parts: show.groundParts})
        // (The ground isn't taken away: its things are.)
        if (cut && selected) deletePicked()
    }

    // The stamp brush (as Factorio's blueprints): what's copied (Ctrl+C,
    // Ctrl+X, a group's stamp) held by the mouse, its ghosts drawn where
    // a click puts it; Q/E turn it (Shift: a quarter), a click stamps a
    // copy (as many as wanted), Esc or another tool lets it go. The
    // editor keeps what's copied (`Copy`), a click is a `Paste` turned.
    let stamp = null
    /** `things` ({file, index} each) copied and held as the stamp, with a block of the ground (`encode.copy`'s area). */
    function holdStamp(things, ground = null) {
        if (!things.length && !ground) return
        if (ground && !ground.parts) {
            $('status').textContent = 'Nothing of the ground is to be copied: pick what in the window of what\'s picked'
            return
        }
        send(encode.copy(things, ground))
        const parts = objects?.instancesOf(new Set(things.map(t => `${t.file}:${t.index}`))) ?? []
        const own = parts.filter(p => !p.helper)
        const n = own.length || 1
        const centre = [own.reduce((a, p) => a + p.floats[0], 0) / n, own.reduce((a, p) => a + p.floats[1], 0) / n]
        const block = ground && blockOf(ground)
        if (block) [centre[0], centre[1]] = block.centre
        // Each as far over the ground as it is now; the doodads off it (their
        // heights fixed) as far from the lowest of them, as `Paste` puts them.
        for (const p of parts) {
            p.over = p.floats[2] - (terrain?.heightAt(p.floats[0], p.floats[1]) ?? 0)
            p.fixed = p.floats[13] < 2 && Math.abs(p.over) > 0.5 / 128
        }
        const lowest = parts.filter(p => p.fixed).reduce((a, p) => !a || p.floats[2] < a.floats[2] ? p : a, null)
        stamp = {parts, lowest, centre, turn: 0, count: things.length, block}
        $('status').textContent = `Stamp: ${[block && `${block.w} × ${block.h} cells of ground`, things.length && `${things.length} ${things.length > 1 ? 'things' : 'thing'}`].filter(Boolean).join(', ')} held · click puts a copy · ${keys.shown('picked.left')} / ${keys.shown('picked.right')} turn · Esc lets go`
        vscode.postMessage({type: 'stamp', stamp: {count: things.length, turn: 0, ground: block && [block.w, block.h]}})
        showStamp()
    }
    function dropStamp() {
        if (!stamp) return
        stamp = null
        objects?.setGhosts(null)
        lines?.set('block', new Float32Array())
        $('status').textContent = ''
        vscode.postMessage({type: 'stamp', stamp: null})
    }
    /** The stamp's ghosts under the mouse, turned as it is. */
    function showStamp() {
        if (!stamp || !objects || !terrain?.ready) return
        const {origin, dir} = rayAt(mouse.x, mouse.y)
        let p = terrain.groundHit(origin, dir)
        if (stamp.block) p = showBlock(p)
        if (!p) {
            objects.setGhosts(null)
            return
        }
        const [sin, cos] = [Math.sin(stamp.turn), Math.cos(stamp.turn)]
        const ghosts = new Map()
        const at = f => {
            const [dx, dy] = [f[0] - stamp.centre[0], f[1] - stamp.centre[1]]
            return [p[0] + dx * cos - dy * sin, p[1] + dx * sin + dy * cos]
        }
        const low = stamp.lowest
        const by = low ? (terrain.heightAt(...at(low.floats)) ?? 0) + low.over - low.floats[2] : 0
        for (const part of stamp.parts) {
            const f = part.floats.slice()
            ;[f[0], f[1]] = at(f)
            // (On ground put as high as it was: as high.)
            if (!stamp.block?.high) f[2] = part.fixed ? f[2] + by : (terrain.heightAt(f[0], f[1]) ?? 0) + part.over
            f[3] += stamp.turn
            f[15] = 1
            const list = ghosts.get(part.model) ?? []
            list.push(...f)
            ghosts.set(part.model, list)
        }
        objects.setGhosts(new Map([...ghosts].map(([m, list]) => [m, new Float32Array(list)])))
    }
    /**
     * A box's lines on the ground: its sides, each cell's too unless it's too
     * large; `z` a place's height, `colour` of the sides.
     */
    function groundLines([l, b, r, t], colour, z, inner = false) {
        const pts = []
        const edge = (x0, y0, x1, y1, c, n) => {
            for (let k = 0; k < n; k++) {
                const [ax, ay] = [x0 + (x1 - x0) * k / n, y0 + (y1 - y0) * k / n]
                const [bx, by] = [x0 + (x1 - x0) * (k + 1) / n, y0 + (y1 - y0) * (k + 1) / n]
                pts.push(ax, ay, z(ax, ay), ...c, 1, bx, by, z(bx, by), ...c, 1)
            }
        }
        const [w, h] = [r - l, t - b]
        if (inner && w * h <= 4096) {
            const dim = colour.map(c => c * 0.6)
            for (let x = l + 1; x < r; x++) edge(x, b, x, t, dim, h)
            for (let y = b + 1; y < t; y++) edge(l, y, r, y, dim, w)
        }
        // (A line is a pixel wide: several beside each other.)
        for (const by of [-0.03, -0.015, 0, 0.015, 0.03]) {
            edge(l, b + by, r, b + by, colour, w * 2), edge(r + by, b, r + by, t, colour, h * 2), edge(r, t + by, l, t + by, colour, w * 2), edge(l + by, t, l + by, b, colour, h * 2)
        }
        return new Float32Array(pts)
    }
    const overGround = (x, y) => (terrain.heightAt(x, y) ?? 0) + 0.08
    /** The ground held as the stamp: its size, its middle, whether it's put as high as it is (`high`), its heights then. */
    function blockOf({cells: [l, b, r, t], parts}) {
        const [w, h] = [r - l, t - b]
        const heights = []
        for (let y = 0; y <= 2 * h; y++) for (let x = 0; x <= 2 * w; x++) heights.push(terrain.heightAt(l + x / 2, b + y / 2) ?? 0)
        // (Its heights and its cliffs both: else it's partly as what's there.)
        return {w, h, centre: [l + w / 2, b + h / 2], heights, high: (parts & 3) === 3}
    }
    /** The stamp's ground drawn as lines where a click at `p` would put it (`block.rs` `Block::corner`); its middle there. */
    function showBlock(p) {
        const {w, h, heights, high} = stamp.block
        if (!p) {
            lines?.set('block', new Float32Array())
            return null
        }
        const quarter = Math.round(stamp.turn / (Math.PI / 2))
        const [sin, cos] = [Math.round(Math.sin(quarter * Math.PI / 2)), Math.round(Math.cos(quarter * Math.PI / 2))]
        const [tw, th] = quarter % 2 ? [h, w] : [w, h]
        const [l, b] = [Math.round(p[0] - tw / 2), Math.round(p[1] - th / 2)]
        const middle = [l + tw / 2, b + th / 2]
        const z = (x, y) => {
            if (!high) return overGround(x, y)
            const [dx, dy] = [x - middle[0], y - middle[1]]
            const [sx, sy] = [dx * cos + dy * sin + w / 2, dy * cos - dx * sin + h / 2]
            const at = (v, most) => Math.max(0, Math.min(2 * most, Math.round(v * 2)))
            return heights[at(sy, h) * (2 * w + 1) + at(sx, w)] + 0.08
        }
        lines?.set('block', groundLines([l, b, l + tw, b + th], [1, 0.85, 0.3], z, true))
        return middle
    }
    /** The stamp turned by `angle` (radians); with ground, by quarters. */
    function turnStamp(angle) {
        if (stamp.block) angle = Math.sign(angle) * Math.PI / 2
        stamp.turn = (stamp.turn + angle) % (2 * Math.PI)
        vscode.postMessage({type: 'stamp', stamp: {count: stamp.count, turn: stamp.turn, ground: stamp.block && [stamp.block.w, stamp.block.h]}})
        showStamp()
    }
    /** A copy of the stamp put where the mouse is at (x, y), turned as it is. */
    function stampAt(x, y, close) {
        if (!terrain?.ready || !stamp) return
        const {origin, dir} = rayAt(x, y)
        send(encode.paste(origin, dir, meets(close), stamp.turn))
    }
    /** The things picked taken away. */
    function deletePicked() {
        send(encode.groupDelete(picks()))
        pickNone()
    }
    /** The thing copied pasted where the ray at a point of the page meets the ground (`Pasted` picks it); `close`: a doodad may go on others. */
    function paste(x, y, close = false) {
        if (!terrain?.ready) return
        const {origin, dir} = rayAt(x, y)
        send(encode.paste(origin, dir, meets(close), stamp?.turn ?? 0))
    }
    function pathingBox(p) {
        const n = brush.pathingSize
        return [Math.floor(p[0] * 4 - n / 2 + 0.5), Math.floor(p[1] * 4 - n / 2 + 0.5), n, SHAPES.indexOf(brush.shape)]
    }
    /** What the terrain's brush at `p` takes (terrain.js): the cells for the
     *  boundary, else the corners; the smallest the nearest (Edits::apply). */
    function brushAt(p) {
        const cells = brush.tool.startsWith('boundary')
        const small = brush.size <= 1 && brush.shape !== 'mask'
        const snap = v => !small ? v : cells ? Math.floor(v) + 0.5 : Math.floor(v + 0.5)
        return [snap(p[0]), snap(p[1]), Math.max(0.5, brush.size / 2), SHAPES.indexOf(brush.shape) + (cells ? 4 : 0)]
    }
    function refreshBrushOverlay() {
        if (!terrain?.ready || NO_BRUSH.includes(brush.tool) || !hover) return
        const {origin, dir} = rayAt(hover.x, hover.y)
        const p = terrain.groundHit(origin, dir)
        if (!p) {
            terrain.brush = [0, 0, 0, 0]
            terrain.pathingBrush = [0, 0, 0, 0]
        } else if (isPathing(brush.tool)) {
            terrain.brush = [0, 0, 0, 0]
            terrain.pathingBrush = pathingBox(p)
        } else {
            terrain.pathingBrush = [0, 0, 0, 0]
            terrain.brush = brushAt(p)
        }
    }
    /** Tools that change nothing more held still: laid there once. */
    const ONCE = ['texture', 'cliffUp', 'cliffDown', 'shallowWater', 'deepWater', 'water', 'dry', 'ramp', 'blight', 'boundaryOn', 'boundaryOff']
    /**
     * The stroke led to the mouse at (`x`, `y`): a step each quarter of the
     * brush along the way, and one where it is now, `held` a tick (the ground
     * goes on rising, as World Editor's), else where a step of its own is
     * left over. The steps wait in `stroke.laid` while the editor works out
     * the last ones, then go all at once: it lays them all and shows them once.
     */
    function lead(x, y, held) {
        if (!stroke || !terrain?.ready) return
        const {origin, dir} = rayAt(x, y)
        const p = terrain.groundHit(origin, dir)
        if (p) {
            const pathing = isPathing(brush.tool)
            const gap = pathing ? Math.max(0.25, brush.pathingSize / 16) : Math.max(0.5, brush.size / 4)
            const lay = q => {
                if (pathing) {
                    const cell = pathingBox(q).slice(0, 2).join(',')
                    if (cell === stroke.cell) return
                    stroke.cell = cell
                }
                stroke.laid.push(encode.brush(stroke.first, [q[0], q[1], terrain.heightAt(q[0], q[1]) + 10], [0, 0, -1], wireBrush()))
                stroke.first = false
            }
            const from = stroke.last
            const d = from ? Math.hypot(p[0] - from[0], p[1] - from[1]) : 0
            const n = Math.floor(d / gap)
            for (let k = 1; k <= n; k++) {
                stroke.last = [from[0] + (p[0] - from[0]) * gap * k / d, from[1] + (p[1] - from[1]) * gap * k / d]
                lay(stroke.last)
            }
            if (!from || (held && (d > 1e-3 || !ONCE.includes(brush.tool)))) {
                stroke.last = [p[0], p[1]]
                lay(p)
            }
        }
        tellStroke()
    }
    /** The steps waiting sent, unless the last ones are still unanswered (`now`: all the same). */
    function tellStroke(now) {
        if (!stroke.laid.length || (stroke.pending && !now)) return
        stroke.pending = true
        for (const f of stroke.laid.splice(0)) send(f)
    }
    // The stamp held: a click puts a copy (before any other use of the click), the mouse moves its ghosts.
    canvas.addEventListener('mousedown', e => {
        if (!stamp || e.button !== 0) return
        e.stopImmediatePropagation()
        e.preventDefault()
        suppressClick = true
        stampAt(e.clientX, e.clientY, e.shiftKey)
    }, true)
    canvas.addEventListener('mousemove', e => {
        if (placeGhost) {
            Object.assign(mouse, {x: e.clientX, y: e.clientY})
            showPlaceGhost()
        }
        if (!stamp) return
        Object.assign(mouse, {x: e.clientX, y: e.clientY})
        showStamp()
    })
    canvas.addEventListener('mouseleave', () => {
        if (placeGhost) objects?.setGhosts(null)
    })

    // The Place tool's type under the mouse: its model (the editor's
    // process reads it, `Ghost`) drawn lit where it would go.
    let placeGhost = null
    let placeType = null
    let ghostAsked = ''
    function askGhost() {
        const key = brush.tool === 'place' && placing.id ? `${placing.kind}:${placing.id}:${placing.player}:${placing.kind < 2 ? JSON.stringify([brush.placeSize, brush.shape, brush.shape === 'mask' && brush.mask, variationSeen >= 0 ? variationSeen : placeVariation()]) : ''}` : ''
        if (key === ghostAsked) return
        ghostAsked = key
        if (!key) {
            placeGhost = null
            objects?.setGhosts(null)
            showPreviewWindow()
            vscode.postMessage({type: 'ghost', ghost: null})
            return
        }
        send(encode.ghostAsk(placing.kind, placing.id, placing.player, variationSeen >= 0 ? {...spread(), variation: variationSeen} : spread()))
    }
    /**
     * The type's variations, under its preview: Random first, then each by its
     * number (the one in its model's name, in a thing's settings): pointed at,
     * it's shown; clicked, all that's put is that one.
     */
    function showPlaceVariations() {
        const box = $('place-variations')
        const n = placeType && placing.kind < 2 ? placeType.variations : 1
        box.hidden = n < 2
        const key = `${placing.kind}:${placing.id}:${n}`
        if (box.dataset.key !== key) {
            box.dataset.key = key
            variationSeen = -1
            box.replaceChildren(...[-1, ...Array.from({length: n}, (_, i) => i)].map(v => {
                const b = document.createElement('button')
                b.type = 'button'
                b.dataset.variation = v
                b.dataset.tip = v < 0 ? 'Random Variation' : `Variation ${v}`
                b.dataset.more = v < 0 ? 'Each put a variation by chance' : 'All put this one'
                if (v < 0) b.innerHTML = '<i class="fa-solid fa-shuffle"></i>'
                else b.textContent = String(v)
                const see = to => {
                    variationSeen = to
                    askGhost()
                }
                b.onmouseenter = () => see(v)
                b.onmouseleave = () => see(-1)
                b.onclick = () => {
                    placing.variations = {...placing.variations, [`${placing.kind}:${placing.id}`]: v}
                    keepPlacing()
                    showPlaceVariations()
                    showBrushes()
                    askGhost()
                }
                return b
            }))
        }
        for (const b of box.children) b.classList.toggle('on', Number(b.dataset.variation) === Math.min(placeVariation(), n - 1))
    }
    function showPlaceGhost() {
        if (!placeGhost || !objects || !terrain?.ready || brush.tool !== 'place') return
        const {origin, dir} = rayAt(mouse.x, mouse.y)
        const p = terrain.groundHit(origin, dir)
        if (!p) {
            objects.setGhosts(null)
            return
        }
        // (One an instance, where the brush puts each.)
        const {floats, spots} = placeGhost
        const f = new Float32Array(floats.length * spots.length / 2)
        for (let i = 0; i * 2 < spots.length; i++) {
            const [x, y] = [p[0] + spots[i * 2] / 128, p[1] + spots[i * 2 + 1] / 128]
            f.set(floats, i * floats.length)
            f.set([x, y, terrain.heightAt(x, y)], i * floats.length)
        }
        objects.setGhosts(new Map([[placeGhost.model, f]]))
    }
    canvas.addEventListener('mousedown', e => {
        if (e.button !== 0 || NO_BRUSH.includes(brush.tool) || !terrain?.ready) return
        stroke = {first: true, pending: false, laid: [], last: null, cell: ''}
        Object.assign(mouse, {x: e.clientX, y: e.clientY})
        lead(mouse.x, mouse.y, true)
    })
    window.addEventListener('mouseup', e => {
        if (e.button !== 0 || !stroke) return
        // The way to where the button was let go, then the end.
        lead(e.clientX ?? mouse.x, e.clientY ?? mouse.y, ONCE.includes(brush.tool))
        tellStroke(true)
        stroke = null
        send(encode.strokeEnd())
    })
    canvas.addEventListener('mousemove', e => {
        Object.assign(mouse, {x: e.clientX, y: e.clientY})
        if (thingDrag) return
        lead(mouse.x, mouse.y)
        if (!NO_BRUSH.includes(brush.tool) && terrain?.ready) {
            const {origin, dir} = rayAt(e.clientX, e.clientY)
            const p = terrain.groundHit(origin, dir)
            if (!p) {
                terrain.brush = [0, 0, 0, 0]
                terrain.pathingBrush = [0, 0, 0, 0]
            } else if (isPathing(brush.tool)) {
                terrain.brush = [0, 0, 0, 0]
                terrain.pathingBrush = pathingBox(p)
            } else {
                terrain.pathingBrush = [0, 0, 0, 0]
                terrain.brush = brushAt(p)
            }
        }
    })
    canvas.addEventListener('mouseleave', () => {
        if (terrain) {
            terrain.brush = [0, 0, 0, 0]
            terrain.pathingBrush = [0, 0, 0, 0]
        }
    })
    setInterval(() => lead(mouse.x, mouse.y, true), 50)

    // The bottom line: where the mouse points on the ground (the game's
    // coordinates, the height, the cell), asked again as the view moves.
    let hover = null
    canvas.addEventListener('mousemove', e => { hover = {x: e.clientX, y: e.clientY} })
    canvas.addEventListener('mouseleave', () => {
        hover = null
        $('cursor').textContent = ''
    })
    setInterval(() => {
        if (!hover || !terrain?.terrain) return
        const {origin, dir} = rayAt(hover.x, hover.y)
        const p = terrain.groundHit(origin, dir)
        if (!p) {
            $('cursor').textContent = ''
            return
        }
        const [ox, oy] = terrain.terrain.offset
        const n = v => Math.round(v).toLocaleString('en-US').replace(/,/g, '\u2009')
        $('cursor').textContent = `X ${n(ox + p[0] * 128)}  Y ${n(oy + p[1] * 128)}  Z ${n(p[2] * 128)}  ·  Cell ${Math.floor(p[0])}, ${Math.floor(p[1])}`
    }, 80)

    // What's placed: the object palette (a kind, a search, a type), the
    // thing picked; Place lays the type where a click meets the ground,
    // a drag of the thing picked moves it, Q and E turn it, Delete takes
    // it away.
    let selected = null
    /** The others picked with it (Shift and a click, a box): {file, index} each. */
    let group = []
    /** Whether the next `Picked` adds to the things picked (a click with Shift). */
    let pickAdds = false
    /** The things picked: the one whose fields show, then the others. */
    const picks = () => selected ? [selected, ...group] : []
    /** The ground picked (the filter's Terrain on): its corners of the grid, left, bottom, right, top; or null. */
    let area = null
    /** `list` picked ({file, index} each), the first the one whose fields show, with the ground `ground`. */
    function pickThings(list, ground = null) {
        area = ground
        showArea()
        selected = list[0] ?? null
        group = list.slice(1)
        objects?.setGroup(new Set(group.map(t => `${t.file}:${t.index}`)))
        const found = selected && objects?.find(selected.file, selected.index)
        objects?.select(found ? found.model : -1, found ? found.instance : -1)
        if (selected) askThing()
        else {
            thing = null
            showThing()
        }
        $('status').textContent = group.length ? `${list.length} picked together` : ''
        showGroups()
    }
    const pickNone = () => pickThings([])

    // The filter of what a click and a drag pick: doodads, destructables,
    // units, items, the ground (`show.pickKinds`, a bit each), kept with the
    // view. What's turned off is let go of what's picked.
    const GROUND = 4
    const pickKindRows = [...$('pick-kinds').querySelectorAll('input')]
    const picksGround = () => !!(show.pickKinds & (1 << GROUND))
    function showPickKinds() {
        const counts = selected ? countsPicked() : [0, 0, 0, 0]
        counts[GROUND] = area ? (area[2] - area[0]) * (area[3] - area[1]) : 0
        for (const input of pickKindRows) {
            const kind = Number(input.dataset.kind)
            input.checked = !!(show.pickKinds & (1 << kind))
            input.parentElement.querySelector('.pick-count').textContent = counts[kind] ? `${counts[kind]}${kind === GROUND ? ' cells' : ''}` : ''
        }
    }
    function setPickKinds(kinds) {
        show.pickKinds = kinds
        applyShow()
        const all = picks()
        const of = objects?.kindOf(new Set(all.map(t => `${t.file}:${t.index}`))) ?? new Map()
        const kept = all.filter(t => kinds & (1 << of.get(`${t.file}:${t.index}`)))
        if (kept.length < all.length || (area && !picksGround())) pickThings(kept, picksGround() ? area : null)
        else showPickKinds()
    }
    for (const input of pickKindRows) input.onchange = () => setPickKinds(show.pickKinds ^ (1 << Number(input.dataset.kind)))
    /** The ground picked drawn on it (the Select tool), said. */
    function showArea() {
        const on = area && brush.tool === 'select' && terrain?.terrain
        lines?.set('area', on ? groundLines(area, [0.35, 1, 0.45], overGround, true) : new Float32Array())
        vscode.postMessage({type: 'area', area})
    }
    /** The corners [l, b, r, t] on the map, a cell at least; null: none of it is. */
    function onMap([l, b, r, t]) {
        const {width, height} = terrain.terrain
        const at = (v, most) => Math.max(0, Math.min(most - 1, Math.round(v)))
        const cells = [at(l, width), at(b, height), at(r, width), at(t, height)]
        return cells[2] > cells[0] && cells[3] > cells[1] ? cells : null
    }
    /** The cells a drag over the ground from `a` to `b` goes over. */
    const cellsOver = (a, b) => onMap([Math.floor(Math.min(a[0], b[0])), Math.floor(Math.min(a[1], b[1])), Math.ceil(Math.max(a[0], b[0])), Math.ceil(Math.max(a[1], b[1]))])
    /** The ground `cells` picked and what stands on it of the kinds the filter lets through; `adds`: with the things picked. */
    function pickGround(cells, adds) {
        const had = adds ? picks() : []
        const seen = new Set(had.map(t => `${t.file}:${t.index}`))
        const there = (objects?.within(cells) ?? []).filter(t => show.pickKinds & shownKinds() & (1 << t.kind) && !seen.has(`${t.file}:${t.index}`)).map(({file, index}) => ({file, index}))
        const all = [...had, ...there]
        pickThings(all, cells)
        $('status').textContent = `${saidGround()} picked${all.length ? `, ${all.length} ${all.length > 1 ? 'things' : 'thing'}` : ''}`
        vscode.postMessage({type: 'picked', text: $('status').textContent})
    }
    const saidGround = () => `Ground, ${area[2] - area[0]} × ${area[3] - area[1]} cells`
    /** The panel's line of what's picked. */
    function showPicked() {
        const all = picks()
        $('thing-hint').textContent = [area && saidGround(), all.length > 1 ? kindsPicked() : all.length && ($('thing-popup-title').dataset.thing || '1 thing')].filter(Boolean).join(' · ') || (picksGround() ? 'Click a thing, or drag over the ground' : 'Click a thing, or drag a box')
        $('thing-open').hidden = !all.length && !area
        showPickKinds()
    }
    $('thing-open').onclick = () => showSelection(true)

    // Groups of things (the editor's, `groups.bni` beside wc3.bni): a new
    // one of those picked; each picked again by its name (Select), the
    // things picked added (+) or taken out (−), renamed, deleted (its
    // things stay). The editor says them as they are after every change.
    let groups = []
    /** A group whose Delete was pressed once: pressed again (in 3 s), it's deleted. */
    let groupDeleting = null
    let groupDeleteTimer = 0
    const groupEdit = (op, group, name = '', things = []) => send(encode.groupEdit(op, group, name, things))
    const groupNew = name => picks().length && groupEdit(0, 0, name ?? `Group ${groups.length + 1}`, picks())
    function groupSelect(i) {
        const g = groups[i]
        if (!g) return
        pickThings(g.things)
        const gone = g.missing ? ` (${g.missing} deleted)` : ''
        $('status').textContent = `${g.name}: ${g.things.length} picked${gone}`
        vscode.postMessage({type: 'picked', text: $('status').textContent})
    }
    function groupRename(i, row) {
        const g = groups[i]
        const input = Object.assign(document.createElement('input'), {type: 'text', value: g.name, className: 'group-name-input'})
        let done = false
        const end = keep => {
            if (done) return
            done = true
            if (keep && input.value.trim() && input.value !== g.name) groupEdit(3, i, input.value)
            else showGroups()
        }
        input.onkeydown = e => {
            e.stopPropagation()
            if (e.key === 'Enter') end(true)
            else if (e.key === 'Escape') end(false)
        }
        input.onblur = () => end(true)
        row.querySelector('.group-select').replaceWith(input)
        input.focus()
        input.select()
    }
    function groupDelete(i) {
        if (groupDeleting !== i) {
            groupDeleting = i
            clearTimeout(groupDeleteTimer)
            groupDeleteTimer = setTimeout(() => {
                groupDeleting = null
                showGroups()
            }, 3000)
            showGroups()
            return
        }
        groupDeleting = null
        groupEdit(4, i)
    }
    const iconButton = (icon, tip, more, onclick, text = '') => {
        const b = document.createElement('button')
        b.type = 'button'
        b.dataset.tip = tip
        if (more) b.dataset.more = more
        b.innerHTML = `<i class="fa-solid fa-${icon}"></i>${text}`
        b.onclick = onclick
        return b
    }
    function showGroups() {
        const any = picks().length > 0
        $('group-new').disabled = !any
        const list = $('group-list')
        if (list.contains(document.activeElement) && document.activeElement instanceof HTMLInputElement) return
        list.replaceChildren(...groups.map((g, i) => {
            const row = document.createElement('div')
            row.className = 'group-row'
            const name = document.createElement('button')
            name.type = 'button'
            name.className = 'group-select'
            name.dataset.tip = 'Select'
            name.dataset.more = 'Pick its things (double click: rename)'
            name.textContent = g.name
            const count = Object.assign(document.createElement('span'), {className: 'group-count', textContent: g.missing ? `${g.things.length} + ${g.missing} deleted` : String(g.things.length)})
            name.append(count)
            name.onclick = () => groupSelect(i)
            name.ondblclick = () => groupRename(i, row)
            const add = iconButton('plus', 'Add Picked', 'The things picked put in it', () => groupEdit(1, i, '', picks()))
            const remove = iconButton('minus', 'Remove Picked', 'The things picked taken out of it (they stay on the map)', () => groupEdit(2, i, '', picks()))
            add.disabled = remove.disabled = !any
            const toStamp = iconButton('stamp', 'To Stamp', 'Its things held by the mouse: a click puts a copy, Esc lets it go', () => holdStamp(g.things))
            toStamp.disabled = !g.things.length
            const rename = iconButton('pen', 'Rename', '', () => groupRename(i, row))
            const del = iconButton('trash', groupDeleting === i ? 'Click again to delete' : 'Delete Group', 'The group goes, its things stay on the map', () => groupDelete(i), groupDeleting === i ? ' Delete?' : '')
            del.classList.toggle('on', groupDeleting === i)
            row.append(name, toStamp, add, remove, rename, del)
            return row
        }))
        if (!groups.length) list.append(Object.assign(document.createElement('span'), {className: 'region-bounds', textContent: 'None: pick things (a box, Shift and a click), then New of picked'}))
    }
    $('group-new').onclick = () => groupNew()
    showGroups()
    let objectEntries = []
    /** The palette's rows as last made, and of what (its kind, its filters): the same again keeps them, and the place it's scrolled to. */
    let objectRows = {made: 0}
    let objectRowsOf = ''
    $('object-search').value = placing.filter
    $('object-search').oninput = () => {
        placing.filter = $('object-search').value
        keepPlacing()
        showObjectList()
    }
    // Players 1 to 12, neutral hostile (12) and passive (15).
    $('object-player').replaceChildren(...[...Array(12).keys(), 12, 15].map(p => Object.assign(document.createElement('option'), {
        value: p,
        textContent: p < 12 ? `Player ${p + 1}` : p === 12 ? 'Neutral Hostile' : 'Neutral Passive',
    })))
    $('object-player').value = String(placing.player)
    $('object-player').onchange = () => {
        placing.player = Number($('object-player').value)
        keepPlacing()
        askGhost()
    }
    // World Editor's Random Rotation and Random Scale: switches; a scale's
    // way (Symmetric, Z only, XY only) as it was last.
    const chanceChanged = () => {
        keepPlacing()
        showRandom()
        showBrushes()
    }
    $('random-rotation').onchange = () => {
        placing.rotation = $('random-rotation').checked
        chanceChanged()
    }
    $('random-scale').onchange = () => {
        placing.scale = $('random-scale').checked ? (placing.kind === 1 ? 1 : placing.scaleBy ?? 1) : 0
        chanceChanged()
    }
    for (const b of $('random-scale-by').children) {
        b.onclick = () => {
            placing.scale = placing.scaleBy = Number(b.dataset.random)
            chanceChanged()
        }
    }
    function showRandom() {
        $('object-random').hidden = placing.kind > 1
        // A type that's of one size alone: said, the switch kept for the next.
        const [low, high] = placeType?.scale ?? [0, 0]
        const one = !!placeType && placing.id && low === high
        $('random-rotation').checked = placing.rotation
        $('random-scale').checked = placing.scale > 0
        $('random-scale-row').classList.toggle('none', one)
        $('random-scale-range').textContent = !placeType || !placing.id ? '' : one ? 'not this type' : `${Number(low.toFixed(2))} to ${Number(high.toFixed(2))}`
        // (A destructable scales all ways alike.)
        $('random-scale-by').hidden = placing.kind === 1 || !placing.scale
        for (const b of $('random-scale-by').children) b.classList.toggle('on', placing.scale === Number(b.dataset.random))
    }
    const paletteOnly = onlySwitch('Custom only', "The map's own types, not the game's", on => {
        placing.custom = on
        keepPlacing()
        showObjectList()
    })
    $('object-only').append(paletteOnly)
    // World Editor's own parts of it: a unit's race, an item's class, a
    // doodad's or destructable's category; each kind's own kept.
    const paletteGroup = groupChoice(group => {
        placing.groups = {...placing.groups, [placing.kind]: group}
        keepPlacing()
        showObjectList()
    })
    $('object-group').append(paletteGroup)
    /** A line in a list instead of what it hasn't. */
    const listNote = text => Object.assign(document.createElement('div'), {className: 'thing-sub', textContent: text})
    function showObjectPalette(entries) {
        objectEntries = entries
        showObjectList()
    }
    function showObjectList() {
        $('object-player').hidden = placing.kind !== 2
        showRandom()
        const words = placing.filter.toLowerCase().split(/\s+/).filter(Boolean)
        const matching = objectEntries
            .filter(e => e.kind === placing.kind)
            .filter(e => words.every(w => `${e.name} ${e.id} ${e.group}`.toLowerCase().includes(w)))
        paletteOnly.show(placing.custom, matching.filter(e => e.custom).length)
        const some = matching.filter(e => e.custom || !placing.custom)
        // (A start location is no race's: with every one.)
        const counts = new Map()
        for (const e of some) if (e.id !== 'sloc' && (placing.hidden || !e.hidden)) counts.set(e.group || 'Other', (counts.get(e.group || 'Other') ?? 0) + 1)
        const group = placing.groups?.[placing.kind] ?? ''
        paletteGroup.show(new Map([...counts].sort((a, b) => a[0].localeCompare(b[0]))), group)
        const found = group ? some.filter(e => e.id === 'sloc' || (e.group || 'Other') === group) : some
        // Those World Editor hides (Placeable In Editor off): counted, and
        // shown when asked.
        const hidden = found.filter(e => e.hidden).length
        const all = found.filter(e => placing.hidden || !e.hidden)
        const more = $('object-hidden')
        more.hidden = hidden === 0
        more.textContent = placing.hidden ? `Hide ${hidden} not placeable in World Editor` : `Show ${hidden} not placeable in World Editor`
        more.title = 'Types whose Placeable In Editor is off (dummies, the game\'s own): World Editor\'s palette hides them, the game places them all the same'
        more.onclick = () => {
            placing.hidden = !placing.hidden
            keepPlacing()
            showObjectList()
        }
        icons.observer?.disconnect()
        // The icons of the rows shown, asked for as they come into view.
        icons.observer = new IntersectionObserver(seen => {
            for (const s of seen) if (s.isIntersecting) wantIcon(s.target.dataset.key)
        }, {root: $('object-list')})
        const of = JSON.stringify([placing.kind, words, placing.custom, placing.hidden, group])
        if (of !== objectRowsOf) $('object-list').scrollTop = 0
        const least = Math.max(of === objectRowsOf ? objectRows.made : 0, all.findIndex(e => e.id === placing.id) + 20)
        objectRowsOf = of
        objectRows = rowsByScroll($('object-list'), all, e => {
            const row = document.createElement('div')
            row.className = 'object' + (e.id === placing.id ? ' on' : '') + (e.custom ? ' custom' : '') + (e.hidden ? ' hidden' : '')
            row.dataset.key = `${e.kind}:${e.id}`
            const icon = document.createElement('canvas')
            icon.className = 'icon'
            icon.width = icon.height = 32
            row.append(icon, document.createTextNode(e.name))
            paintIcon(row)
            row.title = `${e.name} (${e.id})${e.group ? ' · ' + e.group : ''}${e.custom ? ' · the map\'s' : ''}${e.hidden ? ' · Placeable In Editor off' : ''}`
            row.onclick = () => {
                placing.id = e.id
                keepPlacing()
                showObjectList()
                askGhost()
            }
            icons.observer.observe(row)
            return row
        }, least)
        if (!all.length) $('object-list').append(listNote(placing.custom && !matching.some(e => e.custom) ? "None of the map's own" : 'None'))
    }

    // The palette's icons, asked of the editor a few at a time (it reads
    // each once), kept here: `null` for a type without one.
    const icons = {cache: new Map(), wanted: new Set(), timer: 0, observer: null}
    function wantIcon(key) {
        if (icons.cache.has(key) || icons.wanted.has(key)) return
        icons.wanted.add(key)
        icons.timer ||= setTimeout(() => {
            icons.timer = 0
            const batch = [...icons.wanted].slice(0, 64)
            batch.forEach(k => icons.wanted.delete(k))
            for (const k of batch) icons.cache.set(k, undefined)
            send(encode.icons(batch.map(k => {
                const at = k.indexOf(':')
                return [Number(k.slice(0, at)), k.slice(at + 1)]
            })))
            if (icons.wanted.size) wantIcon([...icons.wanted][0])
        }, 30)
    }
    function paintIcon(row) {
        const data = icons.cache.get(row.dataset.key)
        const canvas = row.querySelector('canvas')
        if (!data || !canvas) return
        canvas.width = data.width
        canvas.height = data.height
        canvas.getContext('2d').putImageData(data, 0, 0)
    }

    // Place: the button down lays the type picked, held it lays one at
    // every free spot the mouse goes over (one undo); with Shift doodads
    // go on others.
    let placeStroke = null
    function placeStep(e) {
        const {origin, dir} = rayAt(e.clientX, e.clientY)
        placeStroke.pending = true
        placeStroke.next = null
        send(encode.place(placeStroke.first, meets(e.shiftKey), placing.kind, placing.id, placing.player, placing.kind < 2 ? randomByte() : 0, spread(), origin, dir))
        placeStroke.first = false
    }
    canvas.addEventListener('mousedown', e => {
        if (e.button !== 0 || brush.tool !== 'place' || !placing.id || !terrain?.ready) return
        placeStroke = {first: true, pending: false, next: null}
        placeStep(e)
    })
    window.addEventListener('mousemove', e => {
        if (!placeStroke) return
        if (placeStroke.pending) placeStroke.next = e
        else placeStep(e)
    })
    window.addEventListener('mouseup', e => {
        if (e.button !== 0 || !placeStroke) return
        if (placeStroke.next) placeStep(placeStroke.next)
        placeStroke = null
        send(encode.strokeEnd())
        askSpot(e)
    })
    // What it would cover there, asked for as the mouse goes.
    const spot = {pending: false, next: null}
    function askSpot(e) {
        if (brush.tool !== 'place' || !placing.id || !terrain?.ready || placeStroke) return
        if (spot.pending) {
            spot.next = e
            return
        }
        const {origin, dir} = rayAt(e.clientX, e.clientY)
        spot.pending = true
        spot.next = null
        send(encode.placeSpot(meets(e.shiftKey), placing.kind, placing.id, spread(), origin, dir))
    }
    canvas.addEventListener('mousemove', askSpot)
    canvas.addEventListener('mouseleave', () => {
        spot.next = null
        terrain?.setSpot(null)
    })
    // Select: a drag of the thing picked moves it.
    let thingDrag = null
    // A drag with nothing picked, or with Shift from beside what is: a box;
    // what stands in it picked (with Shift, added). With Shift from what's
    // picked: it's moved by the grid.
    let boxDrag = null
    canvas.addEventListener('mousedown', e => {
        if (e.button !== 0 || brush.tool !== 'select' || !terrain?.ready) return
        suppressClick = false
        if (pullStart(e)) return
        if (selected && e.altKey) {
            e.preventDefault()
            startTurn(angleAt)
            turn.last = angleAt(e)
            canvas.style.cursor = 'grabbing'
            return
        }
        if (!selected || ((e.shiftKey || picksGround()) && !overPicked(...inView(e)))) {
            const {origin, dir} = rayAt(e.clientX, e.clientY)
            boxDrag = {x: e.clientX, y: e.clientY, adds: e.shiftKey, moved: false, ground: picksGround() ? terrain.groundHit(origin, dir) : null}
            return
        }
        // Dragged from where the mouse went down: the things as far as it goes.
        thingDrag = {first: true, pending: false, moved: false, x: e.clientX, y: e.clientY, things: picks()}
    })
    /**
     * A turn by the mouse (Alt and a drag, the window's dial; `angle`: which
     * way a mouse event is from the middle, null: too near it): how far it's
     * gone (radians) and how far the things were told to; asked a step at a
     * time, all of it one undo.
     */
    let turn = null
    /** The things picked turned by `angle` (radians): around their common centre, or each in place (`show.around`). */
    // (One alone: what turns by quarters by one, however small the step.)
    const turnPicked = angle => send(picks().length === 1 ? encode.rotate(picks()[0].file, picks()[0].index, angle) : encode.groupShift(true, picks(), [0, 0, 0], angle, show.around, [1, 1, 1]))
    function startTurn(angle) {
        endShift()
        // (Several: the turn is from none.)
        const facing = !group.length && thing && thing.file === selected.file && thing.index === selected.index ? thing.fields.find(([f]) => f === 'facing')?.[1] : undefined
        turn = {centre: pickedAt(), things: picks(), from: (facing ?? 0) * Math.PI / 180, gone: 0, told: 0, first: true, pending: false, snap: false, last: null, angle}
    }
    /** What a turn is around, where it's drawn (cells): the thing picked, or the common centre of several. */
    function pickedAt() {
        if (group.length && show.around) return objects?.centreOf(new Set(picks().map(t => `${t.file}:${t.index}`))) ?? null
        const found = selected && objects?.find(selected.file, selected.index)
        const data = found && objects.instanceData[found.model]
        const at = found && found.instance * EditorObjects.INSTANCE
        return data ? [data[at], data[at + 1], data[at + 2]] : null
    }
    /** Which way from the turn's centre the mouse is, on the level it's at; null too near it to say. */
    function angleAt({clientX: x, clientY: y}) {
        const at = turn?.centre
        if (!at) return null
        const r = canvas.getBoundingClientRect()
        const m = camera.matrix(r.width / r.height)
        const of = k => m[k] * at[0] + m[k + 4] * at[1] + m[k + 8] * at[2] + m[k + 12]
        const px = r.left + (of(0) / of(3) + 1) / 2 * r.width
        const py = r.top + (1 - of(1) / of(3)) / 2 * r.height
        if (Math.hypot(px - x, py - y) < 10) return null
        const {origin, dir} = rayAt(x, y)
        const t = (at[2] - origin[2]) / dir[2]
        if (!(t > 0)) return null
        return Math.atan2(origin[1] + dir[1] * t - at[1], origin[0] + dir[0] * t - at[0])
    }
    /** Turned on to angle `a` (as the mouse has it; null: nowhere yet). */
    function turnTo(a) {
        if (a === null) {
            turn.last = null
            return
        }
        if (turn.last !== null) turn.gone += Math.atan2(Math.sin(a - turn.last), Math.cos(a - turn.last))
        turn.last = a
        tellTurn()
    }
    /** How far it's to be turned as the mouse is: with Shift to face a step of 15°. */
    function turnWanted() {
        const step = Math.PI / 12
        return turn.snap ? Math.round((turn.from + turn.gone) / step) * step - turn.from : turn.gone
    }
    function tellTurn(last = false) {
        if (turn.pending && !last) return
        const want = turnWanted()
        // (Snapped: nothing before it's moved.)
        if (Math.abs(want - turn.told) < 1e-4 || !turn.gone) return
        send(encode.groupShift(turn.first, turn.things, [0, 0, 0], want, show.around, [1, 1, 1]))
        turn.told = want
        turn.first = false
        turn.pending = true
    }
    function endTurn() {
        tellTurn(true)
        if (!turn.first) send(encode.strokeEnd())
        if (turn.angle === angleAt) suppressClick = true
        canvas.style.cursor = ''
        handles.say(0, 0, '')
        turn = null
        if (group.length) fillThingPopup()
    }
    window.addEventListener('mousemove', e => {
        if (!turn) return
        turn.snap = e.shiftKey
        turnTo(turn.angle(e))
        if (turn.angle !== angleAt) return
        const facing = (turn.from + turnWanted()) * 180 / Math.PI
        handles.say(...inView(e), `${Math.round((turn.things.length > 1 ? facing : (facing % 360 + 360) % 360) * 10) / 10}°`)
    })
    window.addEventListener('mouseup', e => { if (turn && e.button === 0) endTurn() })

    // The frame of handles over what's picked (`handles.js`): a side
    // pulled scales it along that axis of the map, the other side where it
    // is (with Alt both, from its middle), a corner all three ways, the top
    // its height, the ring turns it; with Shift by steps, a side to the edges
    // of its neighbours. One undo a pull.
    const handles = new EditorHandles.Handles(canvas, p => onScreen(p))
    /** The handle being pulled: `start` (`EditorHandles.pulled`'s), the thing, where from, the last mouse. */
    let pull = null
    /** The frame round several things: worked out again when they or where they stand change. */
    let around = {data: null, group: null, hidden: 0, box: null, boxes: [], sizes: 0}
    function severalBox() {
        const hidden = objects.hiddenKinds ?? 0
        if (around.data === objects.instanceData && around.group === group && around.hidden === hidden) return around
        const keys = new Set(picks().map(t => `${t.file}:${t.index}`))
        const boxes = []
        for (const {model, floats, helper} of objects.instancesOf(keys)) {
            if (!helper && !(hidden & (1 << (floats[13] % 4))) && objects.models[model]?.min) boxes.push(EditorHandles.boxOf(objects.models[model], floats, 0))
        }
        const [doodads, destructables] = countsPicked()
        const centre = objects.centreOf(keys)
        // (With a destructable among them only all ways alike: it has one scale.)
        around = {data: objects.instanceData, group, hidden, boxes, box: boxes.length && centre ? EditorHandles.boxAround(boxes, centre) : null, sizes: destructables ? 1 : doodads ? 3 : 0}
        return around
    }
    /** What the frame's of: its box as it's drawn now, its type's limits, its scales; null: no frame. */
    function framed() {
        if (brush.tool !== 'select' || !terrain?.ready || !selected || stamp || !objects || show.gameView) return null
        const t = thing && thing.file === selected.file && thing.index === selected.index && thing.frame?.count === group.length + 1 ? thing : null
        if (group.length) {
            const {box, sizes} = severalBox()
            return t && box && {box, sizes, frame: t.frame, scale: [1, 1, 1], several: true, inPlace: !show.around}
        }
        const {model, instance} = objects.selected
        const data = objects.instanceData?.[model]
        const o = instance * EditorObjects.INSTANCE
        if (!t?.frame || !data || !(o < data.length) || !objects.models[model]?.min || objects.hiddenKinds & (1 << (data[o + 13] % 4))) return null
        const values = new Map(t.fields)
        const one = values.get('scale')
        const scale = one !== undefined ? [one, one, one] : ['x', 'y', 'z'].map(k => values.get(`scale_${k}`))
        const sizes = !(scale[0] > 0 && scale[1] > 0 && scale[2] > 0) ? 0 : one !== undefined ? 1 : 3
        return {box: EditorHandles.boxOf(objects.models[model], data, o), frame: t.frame, scale, sizes}
    }
    function showHandles() {
        const f = framed()
        if (f) handles.show(f.box, f.sizes, f.frame.turns, camera.direction)
        else {
            handles.hide()
            overHandle = false
            if (!pull && !turn) handles.say(0, 0, '')
        }
    }
    /** Whether a point of the view is over what's picked (its box as it's seen). */
    function overPicked(x, y) {
        const f = framed()
        return !!f && (f.several ? severalBox().boxes : [f.box]).some(b => handles.covers(b, x, y))
    }
    const inView = e => {
        const r = canvas.getBoundingClientRect()
        return [e.clientX - r.left, e.clientY - r.top]
    }
    /** The mouse down on a handle or the ring: pulled from there; false: on neither. */
    function pullStart(e) {
        const what = handles.at(...inView(e))
        const f = what && framed()
        if (!f) return false
        e.preventDefault()
        if (what === 'ring') {
            startTurn(angleAt)
            turn.last = angleAt(e)
            canvas.style.cursor = 'grabbing'
            return true
        }
        endShift()
        const {low, high} = f.frame
        const drawn = f.several ? f.scale : f.scale.map((s, k) => Math.min(high[k], Math.max(low[k], s)))
        pull = {start: {...f, handle: what.handle, drawn}, things: picks(), mouse: inView(e), ray: rayAt(e.clientX, e.clientY), others: null, told: '', first: true, pending: false, last: null}
        return true
    }
    /** How far the handle is pulled with the mouse as it is at `e`: what `EditorHandles.pulled` makes of it; null: it can't be said. */
    function pulledTo(e) {
        const {start, mouse: from, ray} = pull
        const {box, handle, frame} = start
        const on = p => p.map((v, k) => v + box.at[k])
        if (handle.axis === null) {
            // As much farther from what stays as the mouse is, on the screen.
            const stays = onScreen(on(EditorHandles.anchorOf(box, handle, e.altKey || start.inPlace, frame.onGrid)))
            if (!stays) return null
            const [ax, ay] = [from[0] - stays[0], from[1] - stays[1]]
            const [x, y] = inView(e)
            const long = Math.max(ax * ax + ay * ay, 400)
            return EditorHandles.pulled(start, Math.max(0.01, 1 + ((x - from[0]) * ax + (y - from[1]) * ay) / long), {both: e.altKey, step: e.shiftKey})
        }
        const p = on(handle.p)
        const lifts = handle.id === 'lift'
        const was = EditorHandles.along(p, handle.axis, ray)
        const now = EditorHandles.along(p, handle.axis, rayAt(e.clientX, e.clientY))
        if (was === null || now === null) return null
        // Its neighbours, looked for once.
        if (e.shiftKey) pull.others ??= EditorHandles.neighbours(objects, box, new Set(pull.things.map(t => `${t.file}:${t.index}`)))
        // (Ten pixels there.)
        const next = [...p]
        next[handle.axis] += 0.1
        const [a, b] = [onScreen(p), onScreen(next)]
        const reach = a && b ? Math.min(1, 1 / Math.max(1e-3, Math.hypot(a[0] - b[0], a[1] - b[1]))) : 0.1
        if (lifts) return EditorHandles.lifted(start, now - was, {step: e.shiftKey, others: pull.others ?? [], reach})
        return EditorHandles.pulled(start, now - was, {both: e.altKey, step: e.shiftKey, others: pull.others ?? [], reach})
    }
    function tellPull(last = false) {
        if (!pull.last || (pull.pending && !last)) return
        const r = pull.last
        const key = JSON.stringify([r.by, r.scale])
        if (key === pull.told) return
        send(encode.groupShift(pull.first, pull.things, r.by, 0, !!pull.start.several && !pull.start.inPlace, r.scale, r.one))
        Object.assign(pull, {told: key, first: false, pending: true})
    }
    window.addEventListener('mousemove', e => {
        if (!pull) return
        const [x, y] = inView(e)
        if (pull.first && !pull.last && Math.hypot(x - pull.mouse[0], y - pull.mouse[1]) < 3) return
        const r = pulledTo(e)
        if (!r) return
        pull.last = r
        handles.say(x, y, ...EditorHandles.said(pull.start, r))
        tellPull()
    })
    window.addEventListener('mouseup', e => {
        if (!pull || e.button !== 0) return
        tellPull(true)
        if (!pull.first) send(encode.strokeEnd())
        pull = null
        suppressClick = true
        handles.say(0, 0, '')
        canvas.style.cursor = handles.cursor(handles.at(...inView(e)))
    })
    /** The mouse over a handle, not pulling: it's lit, the mouse says which way it goes. */
    let overHandle = false
    canvas.addEventListener('mousemove', e => {
        if (pull || turn || e.buttons) return
        const what = handles.at(...inView(e))
        if (!what && !overHandle) return
        overHandle = !!what
        canvas.style.cursor = handles.cursor(what)
        handles.say(...inView(e), ...EditorHandles.about(what))
    })
    canvas.addEventListener('mousemove', e => {
        if (boxDrag) {
            if (Math.abs(e.clientX - boxDrag.x) + Math.abs(e.clientY - boxDrag.y) < 4 && !boxDrag.moved) return
            boxDrag.moved = true
            if (boxDrag.ground) {
                // Over the ground: its cells.
                const {origin, dir} = rayAt(e.clientX, e.clientY)
                const to = terrain.groundHit(origin, dir)
                if (to) boxDrag.cells = cellsOver(boxDrag.ground, to)
                lines?.set('area', boxDrag.cells ? groundLines(boxDrag.cells, [0.35, 1, 0.45], overGround, true) : new Float32Array())
                if (boxDrag.cells) $('status').textContent = `${boxDrag.cells[2] - boxDrag.cells[0]} × ${boxDrag.cells[3] - boxDrag.cells[1]} cells`
                return
            }
            const r = canvas.getBoundingClientRect()
            const b = $('pick-box')
            b.hidden = false
            Object.assign(b.style, {
                left: `${Math.min(boxDrag.x, e.clientX) - r.left}px`, top: `${Math.min(boxDrag.y, e.clientY) - r.top}px`,
                width: `${Math.abs(e.clientX - boxDrag.x)}px`, height: `${Math.abs(e.clientY - boxDrag.y)}px`,
            })
            return
        }
        if (!thingDrag || (Math.abs(e.clientX - thingDrag.x) + Math.abs(e.clientY - thingDrag.y) < 4 && !thingDrag.moved)) return
        if (!thingDrag.moved) {
            // The first step from where it went down.
            thingDrag.moved = true
            const at = rayAt(thingDrag.x, thingDrag.y)
            send(encode.groupMove(true, thingDrag.things, at.origin, at.dir, meets(e.shiftKey), e.shiftKey))
            thingDrag.first = false
        }
        if (thingDrag.pending) return
        const {origin, dir} = rayAt(e.clientX, e.clientY)
        thingDrag.pending = true
        send(encode.groupMove(false, thingDrag.things, origin, dir, meets(e.shiftKey), e.shiftKey))
    })
    window.addEventListener('mouseup', e => {
        if (!boxDrag) return
        const d = boxDrag
        boxDrag = null
        $('pick-box').hidden = true
        if (!d.moved) return
        suppressClick = true
        if (d.ground) {
            if (d.cells) pickGround(d.cells, d.adds)
            else showArea()
            return
        }
        const r = canvas.getBoundingClientRect()
        const clip = (x, y) => [((x - r.left) / r.width) * 2 - 1, 1 - ((y - r.top) / r.height) * 2]
        const [ax, ay] = clip(d.x, d.y)
        const [bx, by] = clip(e.clientX, e.clientY)
        pickBox([Math.min(ax, bx), Math.min(ay, by), Math.max(ax, bx), Math.max(ay, by)], d.adds)
    })
    /** What stands in a box of the view (clip space) picked; `adds`: with those picked. */
    function pickBox(box, adds) {
        if (!objects) return
        const r = canvas.getBoundingClientRect()
        // Of the kinds the filter lets through.
        const inside = objects.inside(camera.matrix(r.width / r.height), box).filter(t => show.pickKinds & shownKinds() & (1 << t.kind)).map(({file, index}) => ({file, index}))
        const had = adds ? picks() : []
        const key = t => `${t.file}:${t.index}`
        const seen = new Set(had.map(key))
        pickThings([...had, ...inside.filter(t => !seen.has(key(t)))], adds ? area : null)
        vscode.postMessage({type: 'picked', text: $('status').textContent})
    }
    window.addEventListener('mouseup', () => {
        if (!thingDrag) return
        const moved = thingDrag.moved
        thingDrag = null
        if (moved) {
            send(encode.strokeEnd())
            suppressClick = true
        }
    })
    let suppressClick = false
    canvas.addEventListener('click', e => {
        if (suppressClick) {
            suppressClick = false
            e.stopImmediatePropagation()
        }
    }, true)

    // The thing picked's fields: those it has, as the editor says (`thing`,
    // asked when it's picked and after every edit), each set as it's typed
    // (in its range) by `ThingSet`: where it is, its facing and scale by the
    // window's own (`popupInput`), the rest its settings (`SETTINGS`). `none`:
    // the value that means it has none of its own, shown empty, and what it
    // is then.
    let thing = null
    const PLAYERS = [...[...Array(24).keys()].map(p => [p, `Player ${p + 1}`]), [24, 'Neutral Hostile'], [25, 'Neutral Victim'], [26, 'Neutral Extra'], [27, 'Neutral Passive']]
    const STEPS = {x: 16, y: 16, z: 16, facing: 15, scale: 0.1, scale_x: 0.1, scale_y: 0.1, scale_z: 0.1}
    const SETTINGS = [
        {field: 'player', label: 'Owner', options: PLAYERS},
        {field: 'color', label: 'Colour', options: [[-1, 'Its owner\'s'], ...PLAYERS.slice(0, 24).map(([p, name]) => [p, `${name}'s`])]},
        {field: 'variation', label: 'Variation', step: 1},
        {field: 'state', label: 'State', options: [[2, 'Normal'], [1, 'Visible, walkable'], [0, 'Invisible, walkable']]},
        {field: 'life', label: 'Life, %', step: 5},
        {field: 'hp', label: 'Hit points, %', step: 5, none: [-1, 'its type\'s']},
        {field: 'mana', label: 'Mana', step: 10, none: [-1, 'its type\'s']},
        {field: 'level', label: 'Level', step: 1},
        {field: 'strength', label: 'Strength', step: 1, none: [0, 'its type\'s']},
        {field: 'agility', label: 'Agility', step: 1, none: [0, 'its type\'s']},
        {field: 'intelligence', label: 'Intelligence', step: 1, none: [0, 'its type\'s']},
        {field: 'gold', label: 'Gold', step: 500},
        {field: 'target_acquisition', label: 'Acquisition range', step: 50, none: [-1, 'normal'], more: 'Empty: as its type is. -2: a camp\'s'},
        {field: 'item_table', label: 'Item table', step: 1, none: [-1, 'none'], more: 'What it drops by a table of the map\'s, by its number'},
    ]
    // The heights of the doodads picked given up: on the ground again, up
    // and down with it (`fixed_z` 0).
    const groundButtons = []
    function groundButton() {
        const button = Object.assign(document.createElement('button'), {type: 'button', className: 'thing-popup-link thing-ground'})
        button.append(Object.assign(document.createElement('i'), {className: 'fa-solid fa-arrows-down-to-line'}))
        button.dataset.tip = 'Reset Height'
        button.dataset.more = 'Puts the doodads picked on the ground, which they then follow. A height typed fixes it'
        button.onclick = e => {
            e.preventDefault()
            resetHeight()
        }
        groundButtons.push(button)
        return button
    }
    function resetHeight() {
        endShift()
        document.activeElement?.blur()
        const things = picks().filter(t => t.file === 0)
        if (things.length) send(encode.thingSet(things, 'fixed_z', 0))
    }
    for (const f of SETTINGS) {
        f.row = Object.assign(document.createElement('label'), {className: 'thing-setting', hidden: true})
        f.row.append(Object.assign(document.createElement('span'), {textContent: f.label}))
        if (f.more) Object.assign(f.row.dataset, {tip: f.label, more: f.more})
        if (f.options) {
            f.input = document.createElement('select')
            f.input.append(...f.options.map(([v, text]) => Object.assign(document.createElement('option'), {value: v, textContent: text})))
        } else {
            f.input = Object.assign(document.createElement('input'), {type: 'number', step: f.step, placeholder: f.none?.[1] ?? ''})
        }
        f.input.dataset.field = f.field
        let timer = 0
        f.input.oninput = () => {
            clearTimeout(timer)
            // All those picked.
            const things = picks()
            const v = f.input.value === '' ? f.none?.[0] : Number(f.input.value)
            if (!things.length || v === undefined || !Number.isFinite(v)) return
            timer = setTimeout(() => send(encode.thingSet(things, f.field, v)), 250)
        }
        f.row.append(f.input)
        $('thing-fields').append(f.row)
    }
    function askThing() {
        if (selected) send(encode.thingAsk(picks()))
        else showThing()
    }
    function showThing() {
        const t = thing && selected && thing.file === selected.file && thing.index === selected.index ? thing : null
        $('thing-panel').hidden = brush.tool !== 'select'
        const values = new Map(t?.fields ?? [])
        const [doodads, destructables] = t && group.length ? countsPicked() : [0, 0]
        for (const f of SETTINGS) {
            f.row.hidden = !values.has(f.field)
            if (f.row.hidden || document.activeElement === f.input) continue
            const v = Math.round(values.get(f.field) * 100) / 100
            if (f.options && ![...f.input.options].some(o => Number(o.value) === v)) {
                f.input.append(Object.assign(document.createElement('option'), {value: v, textContent: String(v)}))
            }
            f.input.value = f.none?.[0] === v ? '' : String(v)
        }
        $('thing-fields').hidden = SETTINGS.every(f => f.row.hidden)
        // (Of several, any may be off it.)
        for (const b of groundButtons) b.disabled = group.length ? !(doodads + destructables) : values.get('fixed_z') !== 1
        showThingLists(t)
        fillThingPopup()
        showPicked()
        usedBy(brush.tool === 'select' ? t?.texts.find(([k]) => k === 'script_name')?.[1] : undefined)
        vscode.postMessage({type: 'thing', thing: t})
    }
    /**
     * Its lists (a hero's inventory, its abilities, its drops), named by
     * the object editor's lists (asked for once); kept while one of them
     * is typed in.
     */
    let listsAsked = false
    function showThingLists(t) {
        const box = $('thing-lists')
        if (box.contains(document.activeElement)) return
        if (t?.texts.length && !listsAsked) {
            listsAsked = true
            for (const k of EditorThingLists.KINDS) send(encode.objectList(k))
        }
        const things = picks()
        EditorThingLists.render(box, t?.texts ?? [], (field, value) => things.length && send(encode.thingSetText(things, field, value)), (kind, id) => objectsPanel.lists.get(kind)?.find(o => o.id === id)?.name)
    }

    // The selection's window, one (its button, I, a double click on a
    // thing; `show.selection`): the settings of what's picked, all of them
    // here. One thing: where it stands, its settings, its lists, its type in
    // the object editor. Several: what's typed is added to where each is
    // (`GroupShift`: zeros, zeros again once it's entered), or set for all
    // (`show.typed`); the settings are set for all. The ground: where, its
    // size, what of it is copied. None: it says so.
    const popupFields = []
    /** Whether a scale typed is all three's. */
    let scaleLinked = true
    const el = (tag, props = {}, ...inside) => {
        const e = Object.assign(document.createElement(tag), props)
        e.append(...inside)
        return e
    }
    function popupInput(name, mark) {
        const input = el('input', {type: 'number', step: STEPS[name]})
        const grip = el('span', {textContent: mark})
        grip.dataset.tip = 'Drag: more to the right, less to the left (Shift: ten times as fast)'
        grip.onmousedown = e => {
            if (e.button !== 0 || !selected || setsAll()) return
            e.preventDefault()
            endShift()
            document.activeElement?.blur()
            scrub = {name, input, things: picks(), several: group.length > 0, from: Number(input.value) || 0, x: e.clientX, by: 0, told: 0, first: true, pending: false}
        }
        // (A label's click goes to its field.)
        grip.onclick = e => { if (scrubbed) e.preventDefault() }
        const box = el('label', {className: 'thing-popup-input'}, grip, input)
        let timer = 0
        input.oninput = () => {
            if (group.length && !setsAll()) {
                typeShift(name, input)
                return
            }
            clearTimeout(timer)
            const at = picks()
            const v = Number(input.value)
            if (!at.length || input.value === '' || !Number.isFinite(v)) return
            const field = scaleLinked && name.startsWith('scale_') ? 'scale_xyz' : name
            timer = setTimeout(() => send(encode.thingSet(at, field, v)), 250)
        }
        input.onblur = endShift
        input.onkeydown = e => {
            if (e.key !== 'Enter' || !group.length) return
            endShift()
            input.select()
        }
        popupFields.push({name, box, input})
        return box
    }
    /** Several picked, what's typed set for all (their places are each their own: not those). */
    const setsAll = () => group.length > 0 && show.typed === 'set'
    // A field's mark (X, Y ...) dragged: its value more to the right, less to
    // the left, live; one undo a drag.
    let scrub = null
    /** Whether the last press on a mark dragged it. */
    let scrubbed = false
    function tellScrub(last = false) {
        const s = scrub
        if (s.by === s.told || (s.pending && !last)) return
        const scale = s.name.startsWith('scale')
        // (Several: times what each is, from 1.)
        const times = scale ? Math.max(0.01, s.from + s.by) / (s.from || 1) : 1
        const of = name => scale && (s.name === name || (scaleLinked && s.name.startsWith('scale_'))) ? times : 1
        send(encode.groupShift(s.first, s.things, ['x', 'y', 'z'].map(k => k === s.name ? s.by : 0), s.name === 'facing' ? s.by * Math.PI / 180 : 0, s.several && show.around, ['scale_x', 'scale_y', 'scale_z'].map(of), s.name === 'scale' ? times : 1))
        Object.assign(s, {told: s.by, first: false, pending: true})
        const said = String(Math.round((scale ? Math.max(0.01, s.from + s.by) : s.from + s.by) * 100) / 100)
        for (const f of popupFields) if (f.name === s.name || (scale && s.several && of(f.name) !== 1)) f.input.value = said
    }
    window.addEventListener('mousemove', e => {
        if (!scrub) return
        const step = (scrub.name.startsWith('scale') ? 0.01 : 1) * (e.shiftKey ? 10 : 1)
        const by = Math.round((e.clientX - scrub.x) * step * 100) / 100
        if (scrub.first && Math.abs(e.clientX - scrub.x) < 3) return
        scrub.by = by
        tellScrub()
    })
    window.addEventListener('mouseup', e => {
        if (!scrub || e.button !== 0) return
        tellScrub(true)
        scrubbed = !scrub.first
        if (scrubbed) send(encode.strokeEnd())
        scrub = null
        fillThingPopup()
    })
    /** Nothing shifted: what a field of several things shows. */
    const still = name => name.startsWith('scale') ? 1 : 0
    /** The shift being typed ({things, by the fields' names, first, timer}); ended (a field left, Enter, another pick), it's one undo. */
    let shift = null
    function typeShift(name, input) {
        const v = Number(input.value)
        if (input.value === '' || !Number.isFinite(v) || (name.startsWith('scale') && v <= 0)) return
        shift ??= {things: picks(), to: new Map(), first: true, timer: 0}
        for (const f of scaleLinked && name.startsWith('scale_') ? ['scale_x', 'scale_y', 'scale_z'] : [name]) {
            shift.to.set(f, v)
            const other = popupFields.find(p => p.name === f).input
            if (other !== input) other.value = input.value
        }
        clearTimeout(shift.timer)
        shift.timer = setTimeout(sendShift, 200)
    }
    function sendShift() {
        shift.timer = 0
        const of = name => shift.to.get(name) ?? still(name)
        if (shift.first && [...shift.to.keys()].every(n => of(n) === still(n))) return
        send(encode.groupShift(shift.first, shift.things, ['x', 'y', 'z'].map(of), of('facing') * Math.PI / 180, show.around, ['scale_x', 'scale_y', 'scale_z'].map(of), of('scale')))
        shift.first = false
    }
    function endShift() {
        if (!shift) return
        if (shift.timer) {
            clearTimeout(shift.timer)
            sendShift()
        }
        if (!shift.first) send(encode.strokeEnd())
        shift = null
        fillThingPopup()
    }
    const popupRow = (label, ...inside) => {
        const row = el('div', {className: 'thing-popup-row'}, el('span', {className: 'thing-popup-label', textContent: label}), el('div', {className: 'thing-popup-inputs'}, ...inside))
        $('thing-popup-fields').append(row)
        return row
    }
    const positionRow = popupRow('Position', popupInput('x', 'X'), popupInput('y', 'Y'), popupInput('z', 'Z'), groundButton())
    // The dial: which way it faces on the map (north up), turned by the mouse.
    const dial = angleDial()
    dial.dataset.tip = 'Drag to turn (with Shift: by 15°); on the map: Alt and a drag'
    dial.onmousedown = e => {
        if (!selected || e.button !== 0) return
        e.preventDefault()
        startTurn(dial.at)
        turn.snap = e.shiftKey
        // Faces where it's pressed.
        turn.last = turn.from
        turnTo(dial.at(e))
    }
    const facingBox = popupInput('facing', '°')
    facingBox.classList.add('after')
    // The same in radians under it.
    const facing = popupFields.find(f => f.name === 'facing')
    facing.other = angleOther(facing.input, 'deg').other
    const radiansBox = el('label', {className: 'thing-popup-input after'}, el('span', {textContent: 'rad', className: 'still'}), facing.other)
    /** Is it being typed in, in either unit? */
    const typedIn = f => document.activeElement === f.input || (f.other && document.activeElement === f.other)
    // Several: turned and scaled around their common centre, or each where it stands.
    const aroundButtons = [[true, 'Common centre'], [false, 'Each in place']].map(([around, textContent]) => el('button', {textContent, onclick: () => {
        endShift()
        show.around = around
        applyShow()
    }}))
    const typedButtons = [['add', 'Added to each'], ['set', 'Set for all']].map(([typed, textContent]) => el('button', {textContent, onclick: () => {
        endShift()
        show.typed = typed
        applyShow()
    }}))
    const typedRow = popupRow('What\'s typed is', el('div', {className: 'thing-popup-choice'}, ...typedButtons))
    $('thing-popup-fields').prepend(typedRow)
    const aroundRow = popupRow('Turn and scale around', el('div', {className: 'thing-popup-choice'}, ...aroundButtons))
    const facingRow = popupRow('Facing', el('div', {className: 'thing-popup-angle'}, facingBox, radiansBox), dial)
    const scaleLink = el('button', {className: 'thing-popup-link'}, el('i'))
    function showLink() {
        scaleLink.classList.toggle('on', scaleLinked)
        scaleLink.firstChild.className = `fa-solid ${scaleLinked ? 'fa-link' : 'fa-link-slash'}`
        scaleLink.dataset.tip = scaleLinked ? 'One scale for all three' : 'Each its own scale'
    }
    scaleLink.onclick = () => {
        scaleLinked = !scaleLinked
        showLink()
    }
    showLink()
    const scaleRow = popupRow('Scale', popupInput('scale_x', 'X'), popupInput('scale_y', 'Y'), popupInput('scale_z', 'Z'), scaleLink)
    // A destructable's: the game scales it all three ways alike.
    const oneScaleRow = popupRow('Scale', popupInput('scale', '×'))
    // The ground picked: where (its left and bottom corners, cells), its size,
    // which parts of it are copied (`block::part`'s bits).
    const groundInputs = [['X', 0], ['Y', 1], ['Width', 2], ['Height', 3]].map(([mark, k]) => {
        const input = el('input', {type: 'number', step: 1, min: k < 2 ? 0 : 1})
        input.oninput = () => {
            const v = Math.round(Number(input.value))
            if (!area || input.value === '' || !Number.isFinite(v)) return
            const [l, b, r, t] = area
            // (Moved, it's as large; what stood on it stays picked.)
            const cells = onMap([[v, b, v + r - l, t], [l, v, r, v + t - b], [l, b, l + v, t], [l, b, r, b + v]][k])
            if (!cells) return
            area = cells
            showArea()
            fillThingPopup()
            showPicked()
        }
        return {input, box: el('label', {className: 'thing-popup-input'}, el('span', {textContent: mark, className: 'still'}), input)}
    })
    const groundRow = (label, ...inside) => {
        $('thing-popup-ground').append(el('div', {className: 'thing-popup-row'}, el('span', {className: 'thing-popup-label', textContent: label}), ...inside))
    }
    groundRow('Ground, in cells', el('div', {className: 'thing-popup-inputs'}, ...groundInputs.slice(0, 2).map(g => g.box)), el('div', {className: 'thing-popup-inputs'}, ...groundInputs.slice(2).map(g => g.box)))
    const GROUND_PARTS = [
        ['Height', 'The heights the brushes raise and lower; as high as it was, wherever it\'s put'],
        ['Cliffs', 'The cliff levels, the ramps, the cliffs\' types; the cliffs around pulled to within two levels'],
        ['Texture', 'The ground\'s textures, each cell\'s variation, the blight'],
        ['Water', 'Where there\'s water, and its level'],
        ['Pathing', 'What was painted of the pathing, and the boundary'],
    ].map(([name, more], bit) => {
        const input = el('input', {type: 'checkbox', onchange: () => {
            show.groundParts ^= 1 << bit
            applyShow()
        }})
        const row = el('label', {className: 'thing-part'}, el('span', {textContent: name}), input)
        Object.assign(row.dataset, {tip: name, more})
        return {row, input}
    })
    groundRow('Copied with it', el('div', {className: 'thing-parts'}, ...GROUND_PARTS.map(p => p.row)))
    function fillGround() {
        $('thing-popup-ground').hidden = !area
        if (!area) return
        const [l, b, r, t] = area
        ;[l, b, r - l, t - b].forEach((v, k) => {
            if (document.activeElement !== groundInputs[k].input) groundInputs[k].input.value = String(v)
        })
        GROUND_PARTS.forEach((p, bit) => { p.input.checked = !!(show.groundParts & (1 << bit)) })
    }
    $('thing-popup-stamp').onclick = () => copy(false)
    /** What the window showed last (its file:index, all of several): another's scales say whether they're linked. */
    let popupOf = null
    let popupWanted = null
    const OBJECT_LISTS = {units: 0, items: 1, destructables: 2, doodads: 3}
    function showSelection(open) {
        endShift()
        popupWanted = null
        show.selection = open
        applyShow()
    }
    /** Opened by a double click: by the mouse (open already, where it is). */
    function openThingPopup(x, y) {
        if (show.selection) return
        const stage = $('thing-popup').parentElement.getBoundingClientRect()
        selectionAt = {x: x - stage.left + 12, y: y - stage.top + 12}
        showSelection(true)
    }
    /** Where it was put, inside the view. */
    function placeSelection() {
        const box = $('thing-popup')
        const stage = box.parentElement
        if (box.hidden) return
        const at = selectionAt ?? {x: 12, y: Infinity}
        const pad = selectionAt ? 4 : 12
        box.style.left = `${Math.round(Math.max(0, Math.min(at.x, stage.clientWidth - box.offsetWidth - pad)))}px`
        box.style.top = `${Math.round(Math.max(0, Math.min(at.y, stage.clientHeight - box.offsetHeight - pad)))}px`
    }
    new ResizeObserver(placeSelection).observe($('thing-popup').parentElement)
    // Moved by its head.
    let headDrag = null
    document.querySelector('.thing-popup-head').addEventListener('mousedown', e => {
        if (e.button !== 0 || e.target.closest('button')) return
        e.preventDefault()
        document.activeElement?.blur()
        headDrag = {dx: e.clientX - $('thing-popup').offsetLeft, dy: e.clientY - $('thing-popup').offsetTop}
    })
    window.addEventListener('mousemove', e => {
        if (!headDrag) return
        selectionAt = {x: e.clientX - headDrag.dx, y: e.clientY - headDrag.dy}
        placeSelection()
    })
    window.addEventListener('mouseup', () => {
        if (!headDrag) return
        headDrag = null
        // (Where it's seen, not how far out the mouse went.)
        selectionAt = {x: $('thing-popup').offsetLeft, y: $('thing-popup').offsetTop}
        keepView()
    })
    /** The window as it is, to the extension (the tests read it). */
    function sayThingPopup() {
        const box = $('thing-popup')
        const fields = Object.fromEntries(popupFields.filter(f => !f.box.hidden).map(f => [f.name, Number(f.input.value)]))
        vscode.postMessage({type: 'thingPopup', popup: {open: !box.hidden, title: $('thing-popup-title').textContent, about: $('thing-popup-about').textContent, where: $('thing-popup-where').textContent, ground: area && {cells: area, parts: show.groundParts}, settings: Object.fromEntries(SETTINGS.filter(f => !f.row.hidden).map(f => [f.field, f.input.value])), lists: [...$('thing-lists').querySelectorAll('.thing-head')].map(h => h.textContent), object: $('thing-popup-object').dataset.type, disabled: $('thing-popup-object').disabled, fields}})
    }
    /** Its type's icon (the palette's), or a picture of its kind. */
    function popupIcon(type, list) {
        const kind = {doodads: 0, destructables: 1, units: 2, items: 3}[list]
        const pictures = ['fa-tree', 'fa-cube', 'fa-user', 'fa-gem']
        const box = $('thing-popup-icon')
        const [canvas, glyph] = box.children
        box.dataset.key = type ? `${kind}:${type}` : ''
        if (type) wantIcon(box.dataset.key)
        const has = !!icons.cache.get(box.dataset.key)
        canvas.hidden = !has
        glyph.hidden = has
        glyph.className = `fa-solid ${area && !selected ? 'fa-mountain' : group.length ? 'fa-object-group' : !selected ? 'fa-arrow-pointer' : pictures[kind] ?? 'fa-location-dot'}`
        if (has) paintIcon(box)
    }
    /** How many doodads, destructables, units and items are picked. */
    const countsPicked = () => objects?.kindsOf(new Set(picks().map(t => `${t.file}:${t.index}`))) ?? [0, 0, 0, 0]
    /** How many of each kind are picked: `8 doodads · 1 unit`. */
    function kindsPicked() {
        const counts = countsPicked()
        return ['doodad', 'destructable', 'unit', 'item'].map((k, i) => counts[i] && `${counts[i]} ${k}${counts[i] > 1 ? 's' : ''}`).filter(Boolean).join(' · ')
    }
    /** Several things' window (none: no fields): what's typed is added to where each is. */
    function fillSeveral(all) {
        const key = all.map(t => `${t.file}:${t.index}`).join()
        if (popupOf !== key) {
            popupOf = key
            scaleLinked = true
            showLink()
        }
        // (The ground's size is typed here.)
        $('thing-popup-title').textContent = all.length ? `${all.length} things picked` : area ? saidGround() : 'Nothing picked'
        $('thing-popup-title').dataset.thing = ''
        $('thing-popup-about').textContent = all.length ? [area && saidGround(), kindsPicked()].filter(Boolean).join(' · ') : area ? 'Nothing on it is picked' : 'With the Select tool: click a thing, or drag a box around several'
        $('thing-popup-where').replaceChildren()
        popupIcon()
        const [doodads, destructables] = countsPicked()
        const set = setsAll()
        const first = new Map(set && thing && thing.file === selected.file && thing.index === selected.index ? thing.fields : [])
        for (const f of popupFields) {
            const of = f.name === 'z' ? doodads + destructables : f.name === 'scale' ? destructables : f.name.startsWith('scale_') ? doodads : 1
            f.box.hidden = !all.length || !of || (set && (f.name === 'x' || f.name === 'y'))
            if (set) {
                // The first's; of the others' kind: none said.
                if (!typedIn(f)) f.input.value = first.has(f.name) ? String(Math.round(first.get(f.name) * 100) / 100) : ''
                continue
            }
            const v = f.name === 'facing' && turn ? Math.round(turn.told * 18000 / Math.PI) / 100 : still(f.name)
            if (!shift && !scrub) f.input.value = String(v)
        }
        $('thing-popup-fields').hidden = !all.length
        positionRow.hidden = set && !(doodads + destructables)
        scaleRow.hidden = !doodads
        oneScaleRow.hidden = !destructables
        dial.hidden = set
        dial.point(turn?.told ?? 0)
        const button = $('thing-popup-object')
        button.hidden = true
        button.dataset.type = ''
    }
    function fillThingPopup() {
        fillGround()
        if ($('thing-popup').hidden) {
            if (!group.length && selected) nameThing()
            sayThingPopup()
            return
        }
        // Another pick: what was typed is of the things before.
        if (shift && shift.things.map(t => `${t.file}:${t.index}`).join() !== picks().map(t => `${t.file}:${t.index}`).join()) return endShift()
        const [doodads, destructables] = countsPicked()
        const all = setsAll()
        const scaled = (kind, both) => `${both ? `${kind}: scale` : 'Scale'}${all ? '' : ' times'}`
        for (const [row, one, several] of [[positionRow, 'Position', all ? 'Height' : 'Move by'], [facingRow, 'Facing', all ? 'Facing' : 'Turn by'], [scaleRow, 'Scale', scaled('Doodads', destructables)], [oneScaleRow, 'Scale', scaled('Destructables', doodads)]]) row.firstChild.textContent = group.length ? several : one
        typedRow.hidden = !group.length
        typedButtons.forEach((b, i) => b.classList.toggle('on', (show.typed === 'set') === !!i))
        aroundRow.hidden = !group.length || all
        $('thing-popup-stamp').parentElement.hidden = !selected && !area
        aroundButtons.forEach((b, i) => b.classList.toggle('on', show.around === !i))
        if (group.length || !selected) fillSeveral(picks())
        else if (!fillOne()) return
        placeSelection()
        sayThingPopup()
    }
    /** The one thing's words: its name (id), what it is or whose, where, its file's number, the regions over it; null: its fields aren't here yet. */
    function nameThing() {
        const t = thing && thing.file === selected.file && thing.index === selected.index ? thing : null
        if (!t) return null
        const texts = new Map(t.texts)
        const type = texts.get('type')
        const said = (texts.get('said') ?? type ?? 'Thing').split(' · ')
        const [, name, id] = said[0].match(/^(.*) \((.{4})\)$/) ?? [null, said[0], type ?? '']
        const part = re => said.slice(1).find(p => re.test(p))
        const [place, file, regions] = [part(/^\(-?\d/), part(/^war3map\S* #\d/), part(/^in /)]
        $('thing-popup-title').textContent = name
        $('thing-popup-title').dataset.thing = name
        $('thing-popup-about').textContent = [id, ...said.slice(1).filter(p => p !== place && p !== file && p !== regions), area && saidGround()].filter(Boolean).join(' · ')
        $('thing-popup-where').replaceChildren(...[[file, 'fa-hashtag'], [regions?.slice(3), 'fa-vector-square']].filter(([text]) => text).map(([text, icon]) => el('div', {}, el('i', {className: `fa-solid ${icon}`}), el('span', {textContent: text}))))
        return {t, texts, type}
    }
    /** The one thing's; false: its fields aren't here yet. */
    function fillOne() {
        const named = nameThing()
        if (!named) return false
        const {t, texts, type} = named
        const list = OBJECT_LISTS[texts.get('type_list')]
        popupIcon(type, texts.get('type_list'))
        const values = new Map(t.fields)
        const key = `${t.file}:${t.index}`
        const other = popupOf !== key
        $('thing-popup-fields').hidden = positionRow.hidden = dial.hidden = false
        for (const f of popupFields) {
            f.box.hidden = !values.has(f.name)
            if (values.has(f.name) && (other || !typedIn(f))) f.input.value = String(Math.round(values.get(f.name) * 100) / 100)
        }
        scaleRow.hidden = !values.has('scale_x')
        oneScaleRow.hidden = !values.has('scale')
        if (other) {
            popupOf = key
            scaleLinked = values.get('scale_x') === values.get('scale_y') && values.get('scale_y') === values.get('scale_z')
            showLink()
        }
        dial.point((values.get('facing') ?? 0) * Math.PI / 180)
        const button = $('thing-popup-object')
        button.hidden = false
        button.disabled = !type || list == null
        button.dataset.type = type ?? ''
        button.title = type ? 'Its type, picked in the object editor' : 'A start location or a random one has no type of the object editor'
        button.onclick = () => {
            if (!type || list == null) return
            for (const p of panels()) if (p !== objectsPanel && p.isOpen) p.close()
            objectsPanel.showObject([list], type)
            showSelection(false)
        }
        return true
    }
    $('thing-popup-close').onclick = () => showSelection(false)
    selectionShown = fillThingPopup
    applyShow()
    canvas.addEventListener('dblclick', e => {
        if (!terrain?.ready || brush.tool !== 'select') return
        // The click before it asked what's under it: the window opens once
        // that's answered (now, when it is already).
        popupWanted = {x: e.clientX, y: e.clientY}
        if (selected) {
            openThingPopup(e.clientX, e.clientY)
            popupWanted = null
        }
    })

    // Sounds (`war3map.w3s`, the Sounds tool): the list, New of a file,
    // the one picked's fields set as they're typed (`SoundSet`: empty is
    // "use default"), Play (its file's bytes asked of the editor, played
    // here), Delete.
    let sounds = []
    let selectedSound = null
    let selectNewSound = false
    /** `w3s_rs::Sound::numbers`' order: where each field is in a sound's `numbers`. */
    const SOUND_NUMBERS = ['fade_in', 'fade_out', 'volume', 'pitch', 'unknown_1', 'unknown_2', 'channel', 'min_distance', 'max_distance', 'distance_cutoff', 'cone_inside', 'cone_outside', 'cone_outside_volume', 'cone_x', 'cone_y', 'cone_z']
    /** What "use default" is stored as: -1, or 2^32. */
    const isDefault = v => v === -1 || v === 4294967296
    const CHANNELS = ['default', 'General', 'Unit Selection', 'Unit Acknowledgement', 'Unit Movement', 'Unit Ready', 'Combat', 'Error', 'Music', 'User Interface', 'Looping Movement', 'Looping Ambient', 'Animations', 'Construction', 'Birth', 'Fire']
    const SOUND_FLAGS = [[1, 'Looping'], [2, '3D sound'], [4, 'Stop when out of range'], [8, 'Music']]
    const SOUND_FIELDS = [
        {field: 'name', label: 'Variable', text: true},
        {field: 'file', label: 'File', text: true, drop: 'sound'},
        {field: 'eax', label: 'EAX', text: true, list: ['DefaultEAXON', 'CombatSoundsEAX', 'KotoDrumsEAX', 'SpellsEAX', 'MissilesEAX', 'HeroAcksEAX', 'DoodadsEAX']},
        ...SOUND_FLAGS.map(([bit, label]) => ({field: 'flags', bit, label})),
        {field: 'channel', label: 'Channel', options: CHANNELS.map((name, i) => [i - 1, name])},
        {field: 'volume', label: 'Volume (0 to 127)', step: 1},
        {field: 'pitch', label: 'Pitch', step: 0.05},
        {field: 'fade_in', label: 'Fade in', step: 1},
        {field: 'fade_out', label: 'Fade out', step: 1},
        {field: 'min_distance', label: 'Min distance', step: 50},
        {field: 'max_distance', label: 'Max distance', step: 50},
        {field: 'distance_cutoff', label: 'Distance cutoff', step: 50},
        {field: 'cone_inside', label: 'Cone inside', step: 5},
        {field: 'cone_outside', label: 'Cone outside', step: 5},
        {field: 'cone_outside_volume', label: 'Cone outside volume', step: 1},
        {field: 'cone_x', label: 'Cone x', step: 0.1},
        {field: 'cone_y', label: 'Cone y', step: 0.1},
        {field: 'cone_z', label: 'Cone z', step: 0.1},
    ]
    for (const f of SOUND_FIELDS) {
        f.row = Object.assign(document.createElement('label'), {className: 'camera-field' + (f.text ? ' sound-text' : f.bit ? ' sound-flag' : ''), textContent: f.label + ' '})
        let timer = 0
        const sendLater = (value, ms) => {
            clearTimeout(timer)
            const index = selectedSound
            if (index === null) return
            timer = setTimeout(() => send(encode.soundSet(index, f.field, value)), ms)
        }
        if (f.bit) {
            f.input = Object.assign(document.createElement('input'), {type: 'checkbox'})
            f.input.onchange = () => {
                const s = sounds[selectedSound]
                if (s) sendLater((f.input.checked ? s.flags | f.bit : s.flags & ~f.bit) >>> 0, 0)
            }
            f.row.prepend(f.input)
        } else if (f.options) {
            f.input = document.createElement('select')
            f.input.append(...f.options.map(([v, text]) => Object.assign(document.createElement('option'), {value: v, textContent: text})))
            f.input.onchange = () => sendLater(f.input.value === '-1' ? '' : f.input.value, 0)
            f.row.append(f.input)
        } else {
            f.input = Object.assign(document.createElement('input'), f.text ? {type: 'text'} : {type: 'number', step: f.step, placeholder: 'default'})
            if (f.list) {
                const list = Object.assign(document.createElement('datalist'), {id: 'sound-eax-list'})
                list.append(...f.list.map(v => Object.assign(document.createElement('option'), {value: v})))
                f.row.append(list)
                f.input.setAttribute('list', list.id)
            }
            f.input.oninput = () => {
                if (f.text && !f.input.value.trim()) return
                sendLater(f.input.value, f.text ? 400 : 250)
            }
            f.row.append(f.input)
        }
        f.input.dataset.field = f.field
        if (f.drop) f.input.dataset.drop = f.drop
        $('sound-fields').append(f.row)
    }
    function showSounds() {
        const s = selectedSound !== null ? sounds[selectedSound] : null
        for (const id of ['sound-play', 'sound-delete']) $(id).disabled = !s
        for (const f of SOUND_FIELDS) {
            f.input.disabled = !s
            if (!s || document.activeElement === f.input) continue
            if (f.bit) f.input.checked = (s.flags & f.bit) !== 0
            else if (f.text) f.input.value = s[f.field]
            else {
                const v = s.numbers[SOUND_NUMBERS.indexOf(f.field)]
                f.input.value = isDefault(v) ? (f.options ? '-1' : '') : String(Math.round(v * 1000) / 1000)
            }
        }
        $('sound-hint').hidden = !!s
        $('sound-hint').textContent = sounds.length ? 'Pick a sound' : 'The map has no sounds'
        const list = $('sound-list')
        if (list.options.length !== sounds.length || sounds.some((x, i) => list.options[i].textContent !== x.name)) {
            list.replaceChildren(...sounds.map((x, i) => Object.assign(document.createElement('option'), {value: i, textContent: x.name, title: x.file})))
        }
        list.value = s ? String(selectedSound) : ''
        vscode.postMessage({type: 'sounds', sounds: {count: sounds.length, names: sounds.map(x => x.name), picked: s && {index: selectedSound, ...s}}})
    }
    $('sound-list').onchange = () => {
        selectedSound = $('sound-list').value === '' ? null : Number($('sound-list').value)
        showSounds()
    }
    $('sound-list').ondblclick = () => $('sound-play').onclick()
    $('sound-new').onclick = () => {
        const file = $('sound-new-file').value.trim()
        if (!file) return
        selectNewSound = true
        send(encode.soundNew(file))
    }
    // The game's and the map's sound files (asked for once), searched: a
    // click takes one as the new sound's file and plays it.
    let soundFiles = null
    let soundsCustom = false
    const soundOnly = onlySwitch('Custom only', "The map's own sound files, not the game's", on => {
        soundsCustom = on
        showSoundFiles()
    })
    $('sound-only').append(soundOnly)
    function showSoundFiles() {
        const words = $('sound-browse-search').value.toLowerCase().split(/\s+/).filter(Boolean)
        const matching = (soundFiles ?? []).filter(f => words.every(w => f.name.toLowerCase().includes(w)))
        soundOnly.show(soundsCustom, matching.filter(f => f.custom).length)
        const found = matching.filter(f => f.custom || !soundsCustom).map(f => f.name)
        const list = $('sound-browse-list')
        list.scrollTop = 0
        rowsByScroll(list, found, f => {
            const row = Object.assign(document.createElement('div'), {className: 'obj-row', textContent: f, title: f})
            row.dataset.file = f
            row.onclick = () => {
                $('sound-new-file').value = f
                for (const r of list.children) r.classList.toggle('on', r === row)
                send(encode.soundPlay(f))
            }
            return row
        })
        if (soundFiles === null) list.append(listNote('Reading the files…'))
        else if (!found.length) list.append(listNote('None'))
        vscode.postMessage({type: 'soundFiles', soundFiles: {count: soundFiles?.length ?? -1, shown: list.querySelectorAll('.obj-row').length, first: found[0] ?? ''}})
    }
    $('sound-browse').onclick = () => {
        $('sound-browser').hidden = !$('sound-browser').hidden
        if (!$('sound-browser').hidden && soundFiles === null) send(encode.soundFiles())
        showSoundFiles()
    }
    $('sound-browse-search').oninput = showSoundFiles
    $('sound-delete').onclick = () => {
        if (selectedSound !== null) send(encode.soundDelete(selectedSound))
    }
    $('sound-play').onclick = () => {
        if (selectedSound !== null) send(encode.soundPlay(sounds[selectedSound].file))
    }
    /** The sound playing, stopped when another starts. */
    let playing = null
    async function playSound(msg) {
        const said = {file: msg.file, bytes: msg.bytes.length, error: msg.error, played: false}
        if (msg.bytes.length) {
            try {
                playing?.stop()
                const audio = new AudioContext()
                const buffer = await audio.decodeAudioData(msg.bytes.slice().buffer)
                playing = audio.createBufferSource()
                playing.buffer = buffer
                playing.connect(audio.destination)
                playing.start()
                said.played = true
            } catch (e) {
                said.error = `Can't play ${msg.file}: ${e.message || e}`
            }
        }
        if (said.error) $('status').textContent = said.error
        vscode.postMessage({type: 'played', played: said})
    }

    // Regions: a click picks one (the last drawn over the point); a drag
    // on the ground makes one, inside the one picked moves it, with Shift
    // moves its nearest corner. Its name is changed as it's typed.
    let regions = []
    let selectedRegion = null
    let regionDrag = null
    let renameTimer = 0
    const worldOf = p => terrain?.terrain ? [p[0] * 128 + terrain.terrain.offset[0], p[1] * 128 + terrain.terrain.offset[1]] : [0, 0]
    function showRegion() {
        const r = selectedRegion !== null ? regions[selectedRegion] : null
        if (brush.tool === 'regions') usedBy(r ? `gg_rct_${ident(r.name)}` : undefined)
        $('region-name').disabled = $('region-delete').disabled = !r
        if (document.activeElement !== $('region-name')) $('region-name').value = r ? r.name : ''
        $('region-bounds').textContent = r ? r.bounds.map(v => Math.round(v)).join(', ') : 'Click a region, or drag to draw one'
        vscode.postMessage({type: 'region', region: r && {name: r.name, bounds: r.bounds}})
    }
    $('region-name').oninput = () => {
        clearTimeout(renameTimer)
        const index = selectedRegion
        const name = $('region-name').value
        if (index === null || !name.trim()) return
        renameTimer = setTimeout(() => send(encode.regionRename(index, name)), 250)
    }
    $('region-delete').onclick = () => {
        if (selectedRegion === null) return
        send(encode.regionDelete(selectedRegion))
        selectedRegion = null
        showRegion()
    }
    canvas.addEventListener('mousedown', e => {
        if (e.button !== 0 || brush.tool !== 'regions' || !terrain?.ready) return
        const from = rayAt(e.clientX, e.clientY)
        const hit = terrain.groundHit(from.origin, from.dir)
        const r = selectedRegion !== null ? regions[selectedRegion] : null
        const [wx, wy] = hit ? worldOf(hit) : [NaN, NaN]
        const inside = r && wx >= r.bounds[0] && wx <= r.bounds[2] && wy >= r.bounds[1] && wy <= r.bounds[3]
        const mode = r && e.shiftKey ? 2 : inside ? 1 : 0
        regionDrag = {from, mode, index: mode ? selectedRegion : -1, first: true, pending: false, moved: false, x: e.clientX, y: e.clientY}
    })
    canvas.addEventListener('mousemove', e => {
        const d = regionDrag
        if (!d || d.pending || (!d.moved && Math.abs(e.clientX - d.x) + Math.abs(e.clientY - d.y) < 4)) return
        d.moved = true
        d.pending = true
        send(encode.region(d.first, d.mode, d.index, d.from, rayAt(e.clientX, e.clientY)))
        if (d.first && d.mode === 0) d.made = true
        d.first = false
    })
    window.addEventListener('mouseup', () => {
        const d = regionDrag
        if (!d) return
        regionDrag = null
        if (!d.moved) {
            // A click: what's there (Picked says the region).
            send(encode.pick(d.from.origin, d.from.dir, poseNow(), false))
            return
        }
        send(encode.strokeEnd())
        if (d.made) selectNewRegion = true
    })
    let selectNewRegion = false

    // Symmetry: areas of the grid where what's done is done again in their
    // mirrors (by the editor's process: brushes, placing, pasting,
    // deleting). A drag on the ground with the tool makes one, of the kind
    // picked; each in the list turned on and off, its kind changed, moved
    // up and down (the lowest on mirrors a point in several), deleted
    // (twice). Kept in symmetry.bni beside wc3.bni.
    let symmetry = {areas: [], overlaps: []}
    let symmetryKind = vscode.getState()?.symmetryKind ?? 2
    let symmetryDrag = null
    let symmetryDeleting = -1
    const SYMMETRY_KINDS = ['Vertical', 'Horizontal', 'Quad']
    const symmetrySend = (op, i, a) => send(encode.symmetryEdit(op, i, a.name, a.kind, a.on, a.cells))
    function showSymmetry() {
        for (const b of $('symmetry-kinds').querySelectorAll('[data-kind]')) b.classList.toggle('on', Number(b.dataset.kind) === symmetryKind)
        const over = new Set(symmetry.overlaps.flat())
        const rows = symmetry.areas.map((a, i) => {
            const on = iconButton(a.on ? 'toggle-on' : 'toggle-off', a.on ? 'On' : 'Off', a.on ? 'What\'s done in it is mirrored (click: off)' : 'Nothing mirrored (click: on)', () => symmetrySend(1, i, {...a, on: !a.on}))
            on.classList.toggle('on-area', a.on)
            const name = el('button', {className: 'group-select', title: 'Look at it; double click: rename'}, el('span', {textContent: a.name}), el('span', {className: 'group-count', textContent: `${a.cells[2] - a.cells[0]}×${a.cells[3] - a.cells[1]}${over.has(i) ? ' ⚠' : ''}`}))
            name.onclick = () => {
                const [x, y] = [(a.cells[0] + a.cells[2]) / 2, (a.cells[1] + a.cells[3]) / 2]
                camera.position = [x, y, camera.heightAt(x, y)]
                camera.pinned = false
            }
            name.ondblclick = () => {
                const input = el('input', {className: 'group-name-input', value: a.name})
                const done = () => {
                    if (input.value.trim() && input.value !== a.name) symmetrySend(1, i, {...a, name: input.value})
                    else showSymmetry()
                }
                input.onkeydown = e => {
                    if (e.key === 'Enter') done()
                    if (e.key === 'Escape') showSymmetry()
                    e.stopPropagation()
                }
                input.onblur = done
                name.replaceWith(input)
                input.focus()
                input.select()
            }
            const kind = el('select', {title: 'How it mirrors'}, ...SYMMETRY_KINDS.map((k, j) => el('option', {value: String(j), textContent: k})))
            kind.value = String(a.kind)
            kind.onchange = () => symmetrySend(1, i, {...a, kind: Number(kind.value)})
            const up = iconButton('arrow-up', 'Up', 'Up the list', () => symmetrySend(3, i, a))
            const down = iconButton('arrow-down', 'Down', 'Down the list: the lowest on mirrors a point in several', () => symmetrySend(4, i, a))
            const del = iconButton('trash', symmetryDeleting === i ? 'Again: delete it' : 'Delete', 'Pressed twice: the area deleted (what was mirrored stays)', () => {
                if (symmetryDeleting === i) {
                    symmetryDeleting = -1
                    symmetrySend(2, i, a)
                } else {
                    symmetryDeleting = i
                    setTimeout(() => {
                        if (symmetryDeleting === i) {
                            symmetryDeleting = -1
                            showSymmetry()
                        }
                    }, 3000)
                    showSymmetry()
                }
            })
            del.classList.toggle('on', symmetryDeleting === i)
            return el('div', {className: 'group-row symmetry-row'}, on, name, kind, up, down, del)
        })
        $('symmetry-list').replaceChildren(...rows)
        $('symmetry-hint').textContent = !symmetry.areas.length
            ? 'Drag on the ground to make an area: what\'s done in it (brushes, placing, pasting, deleting) is done again in its mirrors'
            : symmetry.overlaps.length
                ? 'Areas marked ⚠ overlap: a point in several is mirrored by the lowest of them on; a mirror\'s copy is never mirrored again'
                : 'A mirror\'s copy is never mirrored again'
    }
    for (const b of $('symmetry-kinds').querySelectorAll('[data-kind]')) {
        b.onclick = () => {
            symmetryKind = Number(b.dataset.kind)
            vscode.setState({...(vscode.getState() ?? {}), symmetryKind})
            showSymmetry()
        }
    }
    /** The cells between two ground hits, snapped to the grid's corners. */
    const symmetryCells = (a, b) => [Math.round(Math.min(a[0], b[0])), Math.round(Math.min(a[1], b[1])), Math.round(Math.max(a[0], b[0])), Math.round(Math.max(a[1], b[1]))]
    /** The draft's lines: its box on the ground as it's dragged. */
    function symmetryDraft(cells) {
        lines?.set('symmetryDraft', cells && terrain?.terrain ? groundLines(cells, [1, 1, 1], overGround) : new Float32Array())
    }
    canvas.addEventListener('mousedown', e => {
        if (e.button !== 0 || brush.tool !== 'symmetry' || !terrain?.ready) return
        const from = rayAt(e.clientX, e.clientY)
        const hit = terrain.groundHit(from.origin, from.dir)
        if (hit) symmetryDrag = {from: hit, cells: null}
    })
    canvas.addEventListener('mousemove', e => {
        if (!symmetryDrag) return
        const at = rayAt(e.clientX, e.clientY)
        const hit = terrain.groundHit(at.origin, at.dir)
        if (!hit) return
        symmetryDrag.cells = symmetryCells(symmetryDrag.from, hit)
        symmetryDraft(symmetryDrag.cells)
    })
    window.addEventListener('mouseup', () => {
        const d = symmetryDrag
        if (!d) return
        symmetryDrag = null
        symmetryDraft(null)
        if (d.cells && d.cells[2] > d.cells[0] && d.cells[3] > d.cells[1]) {
            send(encode.symmetryEdit(0, 0, SYMMETRY_KINDS[symmetryKind], symmetryKind, true, d.cells))
        }
    })

    // Cameras: a click picks the one whose target (or eye) is nearest on
    // the screen, a drag from it moves its target over the ground; New
    // from view makes one looking as the view does, Set to view sets the
    // one picked so, Look through it the view as it looks.
    let cameras = []
    let selectedCamera = null
    let cameraDrag = null
    let cameraRenameTimer = 0
    let selectNewCamera = false
    /**
     * Its fields in the panel, each `at` its place in a camera's `view`
     * (`Overlays`'): each set as it's typed (in its range) by `CameraSet`.
     */
    const CAMERA_FIELDS = [
        {field: 'z_offset', label: 'Height', at: 4, min: -100000, max: 100000, step: 10},
        {field: 'rotation', label: 'Rotation', at: 0, min: 0, max: 360, step: 1, angle: 'turn'},
        {field: 'angle_of_attack', label: 'Angle of attack', at: 1, min: 0, max: 360, step: 1, angle: 'turn'},
        {field: 'distance', label: 'Distance', at: 2, min: 1, max: 100000, step: 50},
        {field: 'roll', label: 'Roll', at: 5, min: 0, max: 360, step: 1, angle: 'turn'},
        {field: 'field_of_view', label: 'Field of view', at: 3, min: 1, max: 179, step: 1, angle: 'half'},
    ]
    for (const f of CAMERA_FIELDS) {
        const label = Object.assign(document.createElement('label'), {className: 'camera-field', textContent: f.label + ' '})
        f.input = Object.assign(document.createElement('input'), {type: 'number', min: f.min, max: f.max, step: f.step, disabled: true})
        f.input.dataset.field = f.field
        let timer = 0
        f.input.oninput = () => {
            clearTimeout(timer)
            const index = selectedCamera
            const v = Number(f.input.value)
            if (index === null || f.input.value === '' || !(v >= f.min && v <= f.max)) return
            timer = setTimeout(() => send(encode.cameraSet(index, f.field, v)), 250)
        }
        label.append(f.input)
        if (f.angle) angleInput(f.input, 'deg', f.angle)
        $('camera-fields').append(label)
    }
    const aspect = () => {
        const r = canvas.getBoundingClientRect()
        return r.width / r.height
    }
    /** Where a point (cells) is on the screen, in pixels from the canvas' top left; null behind the view. */
    function onScreen(p) {
        const m = camera.matrix(aspect())
        const x = m[0] * p[0] + m[4] * p[1] + m[8] * p[2] + m[12]
        const y = m[1] * p[0] + m[5] * p[1] + m[9] * p[2] + m[13]
        const w = m[3] * p[0] + m[7] * p[1] + m[11] * p[2] + m[15]
        if (w <= 0) return null
        const r = canvas.getBoundingClientRect()
        return [(x / w + 1) / 2 * r.width, (1 - y / w) / 2 * r.height]
    }
    /** The camera nearest the canvas' point (x, y), within 14 pixels; null none. */
    function cameraAt(x, y) {
        let best = null
        let bestD = 14
        cameras.forEach((c, i) => {
            for (const p of [c.target, c.eye]) {
                const s = onScreen(p)
                const d = s && Math.hypot(s[0] - x, s[1] - y)
                if (s && d < bestD) {
                    best = i
                    bestD = d
                }
            }
        })
        return best
    }
    function showCamera() {
        const c = selectedCamera !== null ? cameras[selectedCamera] : null
        if (brush.tool === 'cameras') usedBy(c ? `gg_cam_${ident(c.name)}` : undefined)
        for (const id of ['camera-name', 'camera-set', 'camera-look', 'camera-delete']) $(id).disabled = !c
        if (document.activeElement !== $('camera-name')) $('camera-name').value = c ? c.name : ''
        for (const f of CAMERA_FIELDS) {
            f.input.disabled = !c
            if (document.activeElement !== f.input && !f.input.closest('.kit-angle')?.matches('.turning, :focus-within')) f.input.value = c ? String(Math.round(c.view[f.at] * 100) / 100) : ''
        }
        $('camera-hint').hidden = !!c
        $('camera-hint').textContent = 'Click a camera, or make one from the view'
        const list = $('camera-list')
        if (list.options.length !== cameras.length || cameras.some((c, i) => list.options[i].textContent !== c.name)) {
            list.replaceChildren(...cameras.map((c, i) => Object.assign(document.createElement('option'), {value: i, textContent: c.name})))
        }
        list.value = c ? String(selectedCamera) : ''
        // The one picked drawn white over the rest.
        const picked = []
        if (c) {
            // A little over the rest, to be drawn over them.
            const line = (a, b) => picked.push(a[0], a[1], a[2] + 0.02, 1, 1, 1, 1, b[0], b[1], b[2] + 0.02, 1, 1, 1, 1)
            line(c.eye, c.target)
            const [x, y, z] = c.target
            line([x - 0.8, y, z], [x + 0.8, y, z])
            line([x, y - 0.8, z], [x, y + 0.8, z])
        }
        lines?.set('cameraPicked', new Float32Array(picked))
        vscode.postMessage({type: 'camera', camera: c && {index: selectedCamera, name: c.name, target: c.target, view: c.view, count: cameras.length}})
    }
    function pickCamera(i) {
        selectedCamera = i
        showCamera()
    }
    $('camera-list').onchange = () => pickCamera($('camera-list').value === '' ? null : Number($('camera-list').value))
    $('camera-list').ondblclick = () => $('camera-look').onclick()
    $('camera-name').oninput = () => {
        clearTimeout(cameraRenameTimer)
        const index = selectedCamera
        const name = $('camera-name').value
        if (index === null || !name.trim()) return
        cameraRenameTimer = setTimeout(() => send(encode.cameraRename(index, name)), 250)
    }
    // The view's field of view (70, World Editor's, but through a camera) and roll.
    const fromView = index => send(encode.cameraView(index, camera.position, camera.distance, camera.horizontal, camera.vertical, camera.fov, camera.roll))
    $('camera-new').onclick = () => {
        selectNewCamera = true
        fromView(-1)
    }
    $('camera-set').onclick = () => selectedCamera !== null && fromView(selectedCamera)
    $('camera-look').onclick = () => {
        const c = selectedCamera !== null ? cameras[selectedCamera] : null
        if (!c) return
        const d = [0, 1, 2].map(k => c.target[k] - c.eye[k])
        const len = Math.hypot(...d) || 1
        camera.position = [...c.target]
        camera.pinned = true
        camera.heightOffset = 0
        camera.distance = Math.max(0.5, len)
        camera.vertical = Math.max(-Math.PI / 2 + 0.001, Math.min(Math.PI / 2 - 0.001, Math.asin(d[2] / len)))
        camera.horizontal = Math.atan2(d[0], d[1])
        camera.fov = Math.max(1, Math.min(179, c.view[3]))
        camera.roll = c.view[5] * Math.PI / 180
    }
    $('camera-delete').onclick = () => {
        if (selectedCamera === null) return
        send(encode.cameraDelete(selectedCamera))
        selectedCamera = null
        showCamera()
    }
    canvas.addEventListener('mousedown', e => {
        if (e.button !== 0 || brush.tool !== 'cameras' || !terrain?.ready) return
        const r = canvas.getBoundingClientRect()
        pickCamera(cameraAt(e.clientX - r.left, e.clientY - r.top))
        if (selectedCamera !== null) cameraDrag = {index: selectedCamera, first: true, pending: false, moved: false, x: e.clientX, y: e.clientY}
    })
    canvas.addEventListener('mousemove', e => {
        const d = cameraDrag
        if (!d || d.pending || (!d.moved && Math.abs(e.clientX - d.x) + Math.abs(e.clientY - d.y) < 4)) return
        d.moved = true
        d.pending = true
        send(encode.camera(d.first, d.index, rayAt(e.clientX, e.clientY)))
        d.first = false
    })
    window.addEventListener('mouseup', () => {
        const d = cameraDrag
        cameraDrag = null
        if (d?.moved) send(encode.strokeEnd())
    })

    function showState(st) {
        $('undo').disabled = !st.undo
        $('redo').disabled = !st.redo
        $('save').disabled = !st.dirty
        $('name').classList.toggle('dirty', st.dirty)
        if (st.message) $('status').textContent = st.message
        vscode.postMessage({type: 'state', state: st})
    }

    // The time of day: the slider, or the day going round.
    $('hours').value = String(light.hours)
    // Dragged, it sets the time (going round, the day goes on from there);
    // held, the day going round doesn't move it under the mouse.
    let holdingHours = false
    $('hours').addEventListener('pointerdown', () => { holdingHours = true })
    window.addEventListener('pointerup', () => { holdingHours = false })
    $('hours').oninput = () => {
        light.setHours(Number($('hours').value), performance.now() / 1000)
        keepView()
    }
    let shownHours = -1
    function showHours(hours) {
        const minutes = Math.floor(hours * 60)
        if (minutes === shownHours) return
        shownHours = minutes
        $('hours-value').textContent = `${String(Math.floor(minutes / 60)).padStart(2, '0')}:${String(minutes % 60).padStart(2, '0')}`
        if (show.cycle && !holdingHours) $('hours').value = String(hours)
    }

    function showNotes() {
        const all = [...mapNotes, ...(terrain?.notes ?? []), ...(terrain?.cliffNotes ?? []), ...(objects?.notes ?? []), ...overlayNotes, ...lightNotes, ...skyNotes]
        const notes = $('notes')
        notes.replaceChildren(...all.map(n => Object.assign(document.createElement('li'), {textContent: n})))
        notes.hidden = !all.length
    }

    /** A message over the view; `reopen` offers to start the editor again. */
    function say(title, text, reopen = false) {
        $('message').hidden = false
        $('message-title').textContent = title
        $('message-text').textContent = text
        $('reopen').hidden = !reopen
    }

    function showMap(m) {
        $('message').hidden = true
        $('name').textContent = m.name || m.project
        const cells = `${Math.max(0, m.width - 1)} × ${Math.max(0, m.height - 1)}`
        const tileset = m.tilesetName ? `${m.tilesetName} (${m.tileset})` : m.tileset
        $('meta').textContent = [cells, tileset, m.author && `by ${m.author}`].filter(Boolean).join(' · ')
        mapNotes = [...m.notes]
        showNotes()
        vscode.postMessage({type: 'map', map: {name: m.name, width: m.width, height: m.height, tileset: m.tileset}})
    }

    /** How many cliffs and ramps stand (their models': `CliffTrans` ...), for the tests. */
    function sayCliffs() {
        const ramp = c => /trans|ramp/i.test(c.path)
        const count = list => list.reduce((n, c) => n + c.instances, 0)
        vscode.postMessage({type: 'cliffs', cliffs: {
            instances: count(terrain.cliffs),
            ramps: count(terrain.cliffs.filter(ramp)),
            missing: terrain.cliffMissing,
            // The cliffs' pieces by their models' variation (`CliffsAAAB1.mdx`: 1).
            byVariation: terrain.cliffs.filter(c => !ramp(c)).reduce((by, c) => {
                const n = Number(/(\d)\.mdx$/i.exec(c.path)?.[1] ?? 0)
                by[n] = (by[n] ?? 0) + c.instances
                return by
            }, [0, 0, 0]),
        }})
    }

    function onFrame(kind, body) {
        let msg
        try {
            msg = decode(kind, body)
        } catch (e) {
            return say('Can\'t read what the editor sent', e.message)
        }
        if (!msg) return
        if (msg.kind === 'map') {
            showMap(msg)
            // (A map opened again: its process asked anew.)
            ghostAsked = ''
        }
        else if (msg.kind === 'ground' && terrain) {
            terrain.setGround(msg)
            for (const t of msg.textures) if (t.error) mapNotes.push(`Ground ${t.id}: ${t.error}`)
            showNotes()
        } else if (msg.kind === 'water' && terrain) {
            terrain.setWater(msg)
            if (msg.error) mapNotes.push(`Water: ${msg.error}`)
            showNotes()
        } else if (msg.kind === 'cliffs' && terrain) {
            terrain.setCliffs(msg)
            showNotes()
            sayCliffs()
        } else if (msg.kind === 'cliffsPart' && terrain) {
            terrain.setCliffsPart(msg)
            showNotes()
            sayCliffs()
        } else if (msg.kind === 'terrainPart' && terrain) {
            terrain.setTerrainPart(msg)
            lampsStale = true
            if (area) showArea()
        } else if (msg.kind === 'instancesPart' && objects) {
            if (objects.moveInstances(msg.moved)) setLamps()
            askThing()
        } else if (msg.kind === 'terrain' && terrain) {
            lastTerrain = msg
            terrain.setTerrain(msg)
            // (A map made smaller: what's left of it.)
            if (area) {
                area = onMap(area)
                showArea()
            }
            // Resized: the view stays over the same ground.
            if (mapPanel.shift) {
                camera.position[0] += mapPanel.shift[0]
                camera.position[1] += mapPanel.shift[1]
                mapPanel.shift = null
            }
            if (!placed) {
                camera.reset(msg.width - 1, msg.height - 1)
                placed = true
            }
            setLamps()
            showNotes()
        } else if (msg.kind === 'objects' && objects) {
            // (All of them anew: the ghost's model isn't where it was.)
            if (msg.firstModel === 0) {
                placeGhost = null
                ghostAsked = ''
            }
            objects.set(msg)
            if (msg.firstModel === 0) objectsPanel.lookAgain()
            showNotes()
        } else if (msg.kind === 'instances' && objects) {
            askGhost()
            objects.setInstances(msg.models)
            setLamps()
            // What's picked, where it is now (an edit moves the instances).
            // (A thing without a model, a random unit, is still there: the
            // editor says when it isn't.)
            const found = selected && objects.find(selected.file, selected.index)
            objects.select(found ? found.model : -1, found ? found.instance : -1)
            askThing()
            if (!drawnSaid) {
                drawnSaid = true
                requestAnimationFrame(() => vscode.postMessage({
                    type: 'drawn',
                    terrain: {
                        width: terrain.terrain.width,
                        height: terrain.terrain.height,
                        layers: terrain.layers ? 1 : 0,
                        water: terrain.water?.count ?? 0,
                        cliffs: terrain.cliffs.reduce((n, c) => n + c.instances, 0),
                        objects: objects.count,
                        animated: objects.models.filter(m => m.anim).length,
                        billboards: objects.models.filter(m => m.billboards).length,
                        startLocations: objects.models.filter(m => /startlocation/i.test(m.path ?? '')).reduce((n, m) => n + m.instances, 0),
                        geosetAnimated: objects.models.filter(m => m.geosetAnimated).length,
                        emitters: objects.particles.count,
                        tails: objects.particles.models.flat().filter(x => x.e.params[14] !== 0).length,
                        modelSpace: objects.particles.models.flat().filter(x => (x.e.params[11] & 0x80000) !== 0).length,
                        ribbons: objects.particles.ribbonCount,
                        error: gl.getError(),
                    },
                }))
            }
        } else if (msg.kind === 'shades' && terrain) {
            terrain.setShades(msg)
        } else if (msg.kind === 'footprints' && terrain) {
            lastPathing = msg.pathing
            terrain.setFootprints(msg)
            vscode.postMessage({type: 'footprints', cells: msg.destructables.data.reduce((n, c) => n + ((c & 48) !== 0 ? 1 : 0), 0)})
        } else if (msg.kind === 'spot') {
            spot.pending = false
            terrain?.setSpot(brush.tool === 'place' ? msg : null)
            vscode.postMessage({type: 'spot', width: msg.width, why: msg.why})
            if (spot.next) askSpot(spot.next)
        } else if (msg.kind === 'overlays' && terrain) {
            lastPathing = msg.pathing
            terrain.setOverlays(msg)
            // (A stroke's end: which lamps light a square goes by the ground's height.)
            if (lampsStale) setLamps()
            regions = msg.regions
            if (selectNewRegion || (regionDrag?.made && selectedRegion === null)) {
                selectedRegion = regions.length - 1
                selectNewRegion = false
            }
            if (selectedRegion !== null && selectedRegion >= regions.length) selectedRegion = null
            showRegion()
            lines?.set('bounds', msg.bounds)
            lines?.set('cameras', msg.cameraLines)
            cameras = msg.cameras
            if (selectNewCamera) {
                selectedCamera = cameras.length - 1
                selectNewCamera = false
            }
            if (selectedCamera !== null && selectedCamera >= cameras.length) selectedCamera = null
            showCamera()
            if (msg.minimap.width) {
                minimap.width = msg.minimap.width
                minimap.height = msg.minimap.height
                minimapImage = new ImageData(new Uint8ClampedArray(msg.minimap.data.buffer, msg.minimap.data.byteOffset, msg.minimap.data.byteLength), msg.minimap.width, msg.minimap.height)
                placeMinimap()
            }
            overlayNotes = msg.notes
            showNotes()
            vscode.postMessage({type: 'overlays', overlays: {
                pathing: msg.pathing.width,
                // The destructables' cells, and their walkable decks.
                destructables: msg.destructables.data.reduce((n, c) => n + ((c & 14) !== 0 ? 1 : 0), 0),
                decks: msg.destructables.data.reduce((n, c) => n + (c & 1), 0),
                regions: msg.regions.length,
                cameras: msg.cameras.length,
                bounds: msg.bounds.length / 7,
                // Where they are (their numbers summed): moved or not.
                boundsAt: msg.bounds.reduce((n, v) => n + v, 0),
                minimap: msg.minimap.width,
                // The first region's name and middle (the game's units).
                region: msg.regions[0] && {name: msg.regions[0].name, x: (msg.regions[0].bounds[0] + msg.regions[0].bounds[2]) / 2, y: (msg.regions[0].bounds[1] + msg.regions[0].bounds[3]) / 2},
            }})
        } else if (msg.kind === 'palette') {
            showPalette(msg)
            mapPanel.setIcons(msg.grounds)
        } else if (msg.kind === 'mapSettings') {
            mapPanel.set(msg)
            vscode.postMessage({type: 'mapSettings', settings: {width: msg.width, height: msg.height, margins: msg.margins, tileset: msg.tileset, mapTiles: msg.mapTiles, tiles: msg.tiles.length}})
        } else if (msg.kind === 'state') {
            if (stroke) {
                stroke.pending = false
                tellStroke()
            }
            if (thingDrag) thingDrag.pending = false
            if (placeStroke) {
                placeStroke.pending = false
                if (placeStroke.next) placeStep(placeStroke.next)
            }
            if (turn) {
                turn.pending = false
                tellTurn()
            }
            if (pull) {
                pull.pending = false
                tellPull()
            }
            if (scrub) {
                scrub.pending = false
                tellScrub()
            }
            if (regionDrag) regionDrag.pending = false
            if (cameraDrag) cameraDrag.pending = false
            showState(msg)
            if (testing && !msg.dirty) {
                testing = false
                vscode.postMessage({type: 'testMap'})
            } else if (testing && msg.message) testing = false
            // A value refused: the thing's fields as they are again.
            if (msg.message && selected) askThing()
            // The object editor's list and fields as they are now (an undo
            // of a string of the map's changes no object data).
            if (objectsPanel.isOpen && !msg.message) send(encode.objectList(objectsPanel.kind))
        } else if (msg.kind === 'sky' && gl) {
            sky?.clear()
            sky = null
            if (msg.models.length) {
                sky = new EditorObjects.Objects(gl)
                sky.set(msg)
                sky.light = msg.light
                sky.setInstances(msg.models.map(m => m.instances))
            }
            skyNotes = msg.notes
            showNotes()
            vscode.postMessage({type: 'sky', path: msg.models[0]?.path ?? ''})
        } else if (msg.kind === 'light' && terrain) {
            light.set(msg)
            terrain.setShadows(msg.shadows)
            lightNotes = msg.notes
            showNotes()
            vscode.postMessage({type: 'light', light: {day: msg.terrain.length > 0, shadows: msg.shadows.width, fog: !!msg.fog}})
        } else if (msg.kind === 'icons') {
            for (const i of msg.icons) {
                const key = `${i.kind}:${i.id}`
                const image = i.width ? new ImageData(new Uint8ClampedArray(i.rgba.buffer, i.rgba.byteOffset, i.rgba.byteLength), i.width, i.height) : null
                // A texture's by its path: the object editor's.
                if (i.kind === 255) {
                    objectsPanel.setIcon(i.id, image)
                    skinPanel.setIcon(i.id, image)
                    continue
                }
                icons.cache.set(key, image)
                const row = $('object-list').querySelector(`[data-key="${CSS.escape(key)}"]`)
                if (row) paintIcon(row)
                if (key === $('thing-popup-icon').dataset.key) fillThingPopup()
            }
            vscode.postMessage({type: 'icons', icons: [...icons.cache.values()].filter(Boolean).length})
        } else if (msg.kind === 'objectPalette') {
            showObjectPalette(msg.entries)
        } else if (msg.kind === 'picked' && objects) {
            if (brush.tool === 'regions') {
                selectedRegion = msg.region
                showRegion()
                $('status').textContent = msg.text
                vscode.postMessage({type: 'picked', text: msg.text})
                return
            }
            const adds = pickAdds
            pickAdds = false
            if (adds && msg.found) {
                // Shift: one more picked together, or one of them let go.
                const t = {file: msg.file, index: msg.index}
                const all = picks()
                const rest = all.filter(p => p.file !== t.file || p.index !== t.index)
                pickThings(rest.length < all.length ? rest : [t, ...all], area)
            } else if (!adds) {
                area = null
                showArea()
                group = []
                objects.setGroup(new Set())
                selected = msg.found ? {file: msg.file, index: msg.index} : null
                objects.select(msg.found ? msg.model : -1, msg.found ? msg.instance : -1)
                if (selected && popupWanted) openThingPopup(popupWanted.x, popupWanted.y)
                popupWanted = null
                askThing()
            }
            const there = msg.count > 1 ? ` · ${msg.nth} of ${msg.count} here (click again: the next)` : ''
            $('status').textContent = group.length ? `${picks().length} picked together` : msg.found ? msg.text + there : ''
            vscode.postMessage({type: 'picked', text: $('status').textContent})
        } else if (msg.kind === 'constants') {
            ;[constantsPanel, skinPanel][msg.book]?.setAll(msg.custom, msg.fields)
        } else if (msg.kind === 'info') {
            infoPanel.set(msg.fields)
        } else if (msg.kind === 'objectEnums') {
            objectsPanel.setEnums(msg.enums)
        } else if (msg.kind === 'objectList') {
            objectsPanel.setList(msg)
            if (EditorThingLists.KINDS.includes(msg.objectKind)) showThingLists(thing)
            if (infoPanel.isOpen) infoPanel.render()
        } else if (msg.kind === 'objectFields') {
            objectsPanel.setFields(msg)
            vscode.postMessage({type: 'objectShown', object: {kind: objectsPanel.kind, id: objectsPanel.picked, open: objectsPanel.isOpen}})
        } else if (msg.kind === 'sounds') {
            sounds = msg.sounds
            if (selectNewSound) {
                selectedSound = sounds.length ? sounds.length - 1 : null
                selectNewSound = false
            }
            if (selectedSound !== null && selectedSound >= sounds.length) selectedSound = null
            showSounds()
        } else if (msg.kind === 'groups') {
            groups = msg.groups
            if (groupDeleting !== null && groupDeleting >= groups.length) groupDeleting = null
            showGroups()
            vscode.postMessage({type: 'groups', groups})
        } else if (msg.kind === 'modelShown') {
            objectsPanel.modelShown(msg)
        } else if (msg.kind === 'ghost') {
            placeGhost = msg.model >= 0 && ghostAsked ? {model: msg.model, floats: msg.floats, spots: msg.spots} : null
            // What its type may be: its variations, its scales.
            placeType = ghostAsked ? {variations: msg.variations, scale: msg.scale} : null
            showPlaceVariations()
            showRandom()
            if (placeGhost) showPlaceGhost()
            showPreviewWindow()
            vscode.postMessage({type: 'ghost', ghost: placeGhost && {model: placeGhost.model, count: placeGhost.spots.length / 2}})
        } else if (msg.kind === 'brushes') {
            savedBrushes = msg.brushes
            showBrushes()
            vscode.postMessage({type: 'brushes', brushes: msg.brushes})
        } else if (msg.kind === 'symmetry') {
            symmetry = {areas: msg.areas, overlaps: msg.overlaps}
            lines?.set('symmetry', new Float32Array(msg.lines))
            showSymmetry()
            vscode.postMessage({type: 'symmetry', symmetry})
        } else if (msg.kind === 'history') {
            history = {undo: msg.undo, redo: msg.redo}
            showHistory()
            vscode.postMessage({type: 'history', history})
        } else if (msg.kind === 'pasted') {
            // The things pasted picked, the first the one whose fields show
            // (not while a stamp's held: its next copy goes on).
            if (!stamp) pickThings(msg.things)
            vscode.postMessage({type: 'pasted', pasted: msg.things})
        } else if (msg.kind === 'mapFound') {
            showFound(msg)
        } else if (msg.kind === 'mapName') {
            if (!mapPick || msg.type !== mapPick.type) return
            if (msg.name) endMapPick(msg.name)
            else $('status').textContent = `${msg.said} (Esc: none)`
        } else if (msg.kind === 'soundFiles') {
            soundFiles = msg.files
            showSoundFiles()
        } else if (msg.kind === 'soundData') {
            playSound(msg)
        } else if (msg.kind === 'thing') {
            thing = msg.fields.length ? msg : null
            if (!thing && selected?.file === msg.file && selected.index === msg.index) selected = null
            showThing()
        } else if (msg.kind === 'error') {
            $('name').textContent = 'Can\'t open the map'
            say('Can\'t open the map', msg.message, true)
            vscode.postMessage({type: 'error', message: msg.message})
        }
    }

    usedByReady = true
    showThing()
    let testMouse = false
    window.addEventListener('message', e => {
        const msg = e.data
        if (msg.type === 'frame') onFrame(msg.kind, msg.body)
        else if (msg.type === 'exit') {
            if (msg.locked) say('Open in another window', msg.message)
            else say('The editor stopped', msg.message, true)
            vscode.postMessage({type: 'error', message: msg.message})
        } else if (msg.type === 'look') {
            // The camera to a point (cells; with `world`, the game's units),
            // from a distance, at angles.
            const offset = msg.world ? terrain?.terrain?.offset ?? [0, 0] : [0, 0]
            const k = msg.world ? 128 : 1
            const [x, y] = [(msg.x - offset[0]) / k, (msg.y - offset[1]) / k]
            camera.position = [x, y, msg.z !== undefined ? msg.z / k : camera.heightAt(x, y)]
            camera.pinned = msg.z !== undefined
            if (msg.distance) camera.distance = msg.distance
            if (msg.horizontal !== undefined) camera.horizontal = msg.horizontal
            if (msg.vertical !== undefined) camera.vertical = msg.vertical
        } else if (msg.type === 'controls') {
            showHelp($('help').hidden)
        } else if (msg.type === 'historyClick') {
            // (The tests: a step of the history window clicked, by its place.)
            $('history-list').children[msg.index]?.click()
        } else if (msg.type === 'symmetryAt') {
            // (The tests: a drag of the Symmetry tool from one ground point to another, cells.)
            symmetryKind = msg.kind ?? symmetryKind
            send(encode.symmetryEdit(0, 0, SYMMETRY_KINDS[symmetryKind], symmetryKind, true, symmetryCells(msg.from, msg.to)))
        } else if (msg.type === 'symmetryRow') {
            // (The tests: a control of an area's row: 0 on/off, 3 up, 4 down, 5 delete; kind: its select set.)
            const row = $('symmetry-list').children[msg.index]
            if (msg.kind !== undefined) {
                const sel = row?.querySelector('select')
                if (sel) {
                    sel.value = String(msg.kind)
                    sel.onchange()
                }
            } else row?.children[msg.control]?.click()
        } else if (msg.type === 'heights') {
            // The ground's height at points along the view's middle row (x: -1 to 1): for the tests.
            const r = canvas.getBoundingClientRect()
            if (msg.around) {
                // Or at cells from the ground under the view's middle (terrain cells).
                const {origin, dir} = rayAt(r.left + r.width / 2, r.top + r.height / 2)
                const p = terrain?.groundHit(origin, dir)
                vscode.postMessage({type: 'heights', heights: msg.around.map(([dx, dy]) => p ? terrain.heightAt(p[0] + dx, p[1] + dy) : null)})
                return
            }
            vscode.postMessage({type: 'heights', heights: (msg.points ?? msg.xs.map(x => [x, 0])).map(([x, y]) => {
                const {origin, dir} = rayAt(r.left + (x + 1) / 2 * r.width, r.top + (1 - y) / 2 * r.height)
                const p = terrain?.groundHit(origin, dir)
                return p ? p[2] : null
            })})
        } else if (msg.type === 'drawnKinds') {
            reportDrawn()
        } else if (msg.type === 'editorKey') {
            // A key VS Code has too (package.json gives it here, as when the
            // page hasn't the focus): what it's of now, once a press.
            if (msg.key !== lastPress.combo || performance.now() - lastPress.time > 500) pressKey(msg.key)
        } else if (msg.type === 'keys') {
            // The setting changed (here, in another window, by hand).
            keys.set(msg.keys)
            if (!keyList.waits) keyList.render()
            sayKeys()
        } else if (msg.type === 'keyList') {
            // The keys' page (`open`) and what it shows: for the tests.
            if (msg.open !== undefined) {
                showHelp(msg.open)
                showHelpPage(true)
            }
            vscode.postMessage({type: 'keyList', keyList: {rows: Object.fromEntries([...document.querySelectorAll('.key-row')].map(r => [r.dataset.action, [...r.querySelectorAll('.key-cap')].map(c => c.textContent)])), taken: document.querySelector('.key-taken')?.textContent ?? '', tips: Object.fromEntries([...document.querySelectorAll('button[data-action]')].map(b => [b.dataset.action, b.dataset.key ?? ''])), grid}})
        } else if (msg.type === 'historyWindow') {
            toggleHistory(msg.open ?? $('history').hidden)
        } else if (msg.type === 'gameView') {
            camera.gameView()
        } else if (msg.type === 'tools') {
            // The tools' window, as its button does: for the tests.
            toggle(toolsPanel)
        } else if (msg.type === 'hover') {
            // The mouse over a point of the view (-1 to 1, y up): for the tests.
            const r = canvas.getBoundingClientRect()
            canvas.dispatchEvent(new MouseEvent('mousemove', {bubbles: true, clientX: r.left + (msg.x + 1) / 2 * r.width, clientY: r.top + (1 - msg.y) / 2 * r.height}))
        } else if (msg.type === 'wheel') {
            // The wheel or the trackpad over the middle (`events`: each a
            // WheelEvent's fields); the camera then: for the tests.
            const r = canvas.getBoundingClientRect()
            for (const init of msg.events) canvas.dispatchEvent(new WheelEvent('wheel', {clientX: r.left + r.width / 2, clientY: r.top + r.height / 2, bubbles: true, cancelable: true, ...init}))
            vscode.postMessage({type: 'cameraAt', cameraAt: {position: [...camera.position], distance: camera.distance, horizontal: camera.horizontal, vertical: camera.vertical}})
        } else if (msg.type === 'key') {
            // A key held for a while; where the camera is then: for the tests.
            const key = {key: msg.key, code: msg.code ?? msg.key, bubbles: true, cancelable: true, ctrlKey: !!msg.ctrl, shiftKey: !!msg.shift, altKey: !!msg.alt}
            canvas.dispatchEvent(new KeyboardEvent('keydown', key))
            setTimeout(() => {
                window.dispatchEvent(new KeyboardEvent('keyup', key))
                camera.update()
                const eye = camera.eye()
                vscode.postMessage({type: 'cameraAt', cameraAt: {position: [...camera.position], over: eye[2] - camera.heightAt(eye[0], eye[1])}})
            }, msg.ms ?? 50)
        } else if (msg.type === 'corner') {
            // A corner of the terrain last sent (cells): for the tests.
            const t = lastTerrain
            const i = msg.y * t.width + msg.x
            vscode.postMessage({type: 'corner', corner: {height: t.heights[i], water: t.water[i], wet: (t.corners[i] & 1) !== 0, blight: (t.corners[i] & 8) !== 0, boundary: (t.corners[i] & 2) !== 0}})
        } else if (msg.type === 'pathingCell') {
            // A cell of the pathing map last sent (pathing coordinates from bottom left): for the tests.
            const p = lastPathing
            const flags = p && msg.x >= 0 && msg.y >= 0 && msg.x < p.width && msg.y < p.height ? p.data[msg.y * p.width + msg.x] : -1
            vscode.postMessage({type: 'pathingCell', pathingCell: {x: msg.x, y: msg.y, flags, width: p?.width ?? 0, height: p?.height ?? 0}})
        } else if (msg.type === 'brush') {
            // A stroke at points of the view (-1 to 1, y up), as the mouse
            // would lay it, or at points of the map (`cells`, from above): for the tests.
            const next = {...msg.brush}
            if (next.tool === 'pathing') next.tool = brush.pathingOp || 'pathingReplace'
            Object.assign(brush, next)
            if (isPathing(brush.tool)) {
                brush.pathingOp = brush.tool
                if (next.pathingSize === undefined && next.size !== undefined) {
                    brush.pathingSize = Math.max(1, Math.round(next.size * 4))
                }
            }
            showTools()
            const r = canvas.getBoundingClientRect()
            const rays = msg.cells
                ? msg.cells.map(([x, y]) => ({origin: [x, y, 1000], dir: [0, 0, -1]}))
                : msg.points.map(p => camera.ray(p[0], p[1], r.width / r.height))
            const wb = wireBrush()
            rays.forEach(({origin, dir}, i) => send(encode.brush(i === 0, origin, dir, wb)))
            send(encode.strokeEnd())
        } else if (msg.type === 'place') {
            // A type placed at a point of the view: for the tests.
            const r = canvas.getBoundingClientRect()
            const {origin, dir} = camera.ray(msg.x, msg.y, r.width / r.height)
            send(encode.place(true, meets(msg.close), msg.kind, msg.id, msg.player ?? 0, msg.random ?? 0, {size: msg.size ?? 1, shape: msg.shape ?? 'circle', mask: brush.mask}, origin, dir))
            send(encode.strokeEnd())
        } else if (msg.type === 'copy' && selected) {
            // The thing picked copied or cut (`cut`): for the tests.
            copy(!!msg.cut)
        } else if (msg.type === 'paste') {
            // The thing copied pasted at a point of the view: for the tests.
            const r = canvas.getBoundingClientRect()
            const {origin, dir} = camera.ray(msg.x, msg.y, r.width / r.height)
            send(encode.paste(origin, dir, meets(msg.close)))
        } else if (msg.type === 'mouse') {
            // Mouse events over the view (x, y: -1 to 1, y up; or over what `on`
            // names), with the keys held: for the tests.
            // (The real mouse over the window no longer heard: it would end their drags.)
            if (!testMouse) {
                testMouse = true
                for (const t of ['mousedown', 'mousemove', 'mouseup', 'click']) window.addEventListener(t, e => { if (e.isTrusted) e.stopImmediatePropagation() }, true)
            }
            const on = msg.on ? document.querySelector(msg.on) : canvas
            const r = on.getBoundingClientRect()
            for (const [event, x, y] of msg.events) {
                on.dispatchEvent(new MouseEvent(event, {clientX: r.left + (x + 1) / 2 * r.width, clientY: r.top + (1 - y) / 2 * r.height, buttons: msg.buttons ?? (event === 'mouseup' ? 0 : 1), altKey: !!msg.alt, shiftKey: !!msg.shift, bubbles: true, cancelable: true}))
            }
        } else if (msg.type === 'handles') {
            // Where the frame's handles are (-1 to 1, y up), what's said beside the mouse: for the tests.
            const r = canvas.getBoundingClientRect()
            const at = ([x, y]) => [x / r.width * 2 - 1, 1 - y / r.height * 2]
            vscode.postMessage({type: 'handles', handles: handles.box && {places: Object.fromEntries(handles.places.map(p => [p.handle.id, at(p.at)])), ring: handles.ringAt.map(at), straight: handles.box.straight, at: handles.box.at, lo: handles.box.lo, hi: handles.box.hi}, said: handles.label.hidden ? '' : [...handles.label.children].map(c => c.textContent).join(' | ')})
        } else if (msg.type === 'shift') {
            // A value typed in a field of the selection's window (`enter`: and entered): for the tests.
            const {input} = popupFields.find(f => f.name === msg.field)
            input.focus()
            input.value = String(msg.value)
            input.dispatchEvent(new InputEvent('input'))
            if (msg.enter) input.dispatchEvent(new KeyboardEvent('keydown', {key: 'Enter'}))
        } else if (msg.type === 'drag') {
            // The things picked dragged from a point of the view (`from`, else the
            // middle) to another, as the mouse would: for the tests.
            if (!selected) return
            const r = canvas.getBoundingClientRect()
            const [fx, fy] = msg.from ?? [0, 0]
            const from = camera.ray(fx, fy, r.width / r.height)
            const {origin, dir} = camera.ray(msg.x, msg.y, r.width / r.height)
            send(encode.groupMove(true, picks(), from.origin, from.dir, meets(msg.close), !!msg.snap))
            send(encode.groupMove(false, picks(), origin, dir, meets(msg.close), !!msg.snap))
            send(encode.strokeEnd())
        } else if (msg.type === 'group') {
            // A group's button pressed (`action`: new, add, remove, select, rename, delete; `group` its index), as the mouse would: for the tests.
            if (msg.action === 'new') groupNew(msg.name)
            else if (msg.action === 'add') groupEdit(1, msg.group, '', picks())
            else if (msg.action === 'remove') groupEdit(2, msg.group, '', picks())
            else if (msg.action === 'select') groupSelect(msg.group)
            else if (msg.action === 'rename') groupEdit(3, msg.group, msg.name)
            else if (msg.action === 'delete') {
                groupDelete(msg.group)
                groupDelete(msg.group)
            }
        } else if (msg.type === 'stamp') {
            // The stamp brush, as the keys and the mouse do (`action`: hold the things picked, or a group's; turn by `angle`; at a point of the view; drop): for the tests.
            if (msg.action === 'hold') msg.group !== undefined ? holdStamp(groups[msg.group]?.things ?? []) : copy(false)
            else if (msg.action === 'turn' && stamp) turnStamp(msg.angle)
            else if (msg.action === 'drop') dropStamp()
            else if (msg.action === 'at') {
                const r = canvas.getBoundingClientRect()
                const [x, y] = [r.left + (msg.x + 1) / 2 * r.width, r.top + (1 - msg.y) / 2 * r.height]
                Object.assign(mouse, {x, y})
                showStamp()
                if (msg.put) stampAt(x, y, !!msg.close)
            }
        } else if (msg.type === 'pickKinds') {
            // What a click and a box pick (bits: 1 doodads, 2 destructables, 4 units, 8 items, 16 the ground): for the tests.
            setPickKinds(msg.kinds)
        } else if (msg.type === 'pickGround') {
            // The ground of cells [left, bottom, right, top] picked, as a drag over it: for the tests.
            pickGround(msg.cells, !!msg.adds)
        } else if (msg.type === 'box') {
            // What stands in a box of the view (x0, y0, x1, y1: -1 to 1, y up) picked,
            // with Shift (`adds`) added: for the tests.
            pickBox([msg.x0, msg.y0, msg.x1, msg.y1], !!msg.adds)
        } else if (msg.type === 'region') {
            // A region's drag between points of the view: for the tests.
            const r = canvas.getBoundingClientRect()
            const ray = p => camera.ray(p[0], p[1], r.width / r.height)
            const index = msg.mode ? selectedRegion ?? -1 : -1
            send(encode.region(true, msg.mode, index, ray(msg.from), ray(msg.to)))
            send(encode.strokeEnd())
            if (msg.mode === 0) selectNewRegion = true
        } else if (msg.type === 'fov') {
            // The view's field of view (and roll): for the tests.
            // And where it looks from.
            for (const k of ['fov', 'roll', 'vertical', 'horizontal', 'distance', 'position']) if (msg[k] !== undefined) camera[k] = msg[k]
        } else if (msg.type === 'camera') {
            // The Cameras tool's, for the tests: `new` from the view, `pick`
            // one (`index`), `drag` the one picked to a point of the view,
            // `set` it to the view, `look` through it, `rename`, a `field` typed, `delete`.
            const c = selectedCamera
            if (msg.action === 'new') $('camera-new').onclick()
            else if (msg.action === 'pick') pickCamera(msg.index)
            else if (msg.action === 'set') $('camera-set').onclick()
            else if (msg.action === 'look') {
                $('camera-look').onclick()
                vscode.postMessage({type: 'camera', camera: c !== null && {index: c, name: cameras[c].name, target: cameras[c].target, view: cameras[c].view, count: cameras.length, looking: {position: camera.position, distance: camera.distance, horizontal: camera.horizontal, vertical: camera.vertical, fov: camera.fov, roll: camera.roll}}})
            } else if (msg.action === 'rename' && c !== null) send(encode.cameraRename(c, msg.name))
            else if (msg.action === 'field') {
                // As typed in its field (`field_of_view` ...).
                const f = CAMERA_FIELDS.find(f => f.field === msg.field)
                f.input.value = String(msg.value)
                f.input.oninput()
            } else if (msg.action === 'delete') $('camera-delete').onclick()
            else if (msg.action === 'drag' && c !== null) {
                send(encode.camera(true, c, camera.ray(msg.x, msg.y, aspect())))
                send(encode.strokeEnd())
            }
        } else if (msg.type === 'usedBy') {
            showUsedBy(msg)
        } else if (msg.type === 'trg') {
            // The trigger editor's logic, for its panel.
            triggerEditor?.receive(msg.msg)
        } else if (msg.type === 'openUse') {
            // A use of what's picked clicked (`index`): for the tests.
            $('used-by').querySelectorAll('.used-row')[msg.index]?.onclick()
        } else if (msg.type === 'showOnMap') {
            // A name shown on the map, as a trigger's parameter dialog shows it: for the tests.
            send(encode.mapFind(msg.name))
        } else if (msg.type === 'pickOnMap') {
            // A pick on the map begun, as a trigger's parameter dialog begins it: for the tests.
            toggle(triggersPanel)
            startMapPick(msg.kind, () => {})
        } else if (msg.type === 'mapPickEsc') {
            if (mapPick) endMapPick(null)
        } else if (msg.type === 'mapPickAt') {
            // A click while picking on the map, at a point of the view (-1 to 1, y up): for the tests.
            const r = canvas.getBoundingClientRect()
            if (mapPick) mapPickAt(r.left + (msg.x + 1) / 2 * r.width, r.top + (1 - msg.y) / 2 * r.height)
        } else if (msg.type === 'button') {
            // A button of the page's pressed (`id`): for the tests.
            $(msg.id)?.onclick()
        } else if (msg.type === 'objectFile') {
            // A path the extension's dialog gave (or the tests): the kind exported there, or imported from it.
            send(msg.action === 'export' ? encode.objectExport(msg.kind, msg.path) : encode.objectImport(msg.kind, msg.path))
        } else if (msg.type === 'pathingFile') {
            send(msg.action === 'export' ? encode.pathingExport(msg.path) : encode.pathingImport(msg.path))
        } else if (msg.type === 'constants') {
            // The gameplay constants' panel (`book` 1: the game interface's), for the tests:
            // `open`, a field `set` (`id`, `value`), `close`.
            const panel = msg.book === 1 ? skinPanel : constantsPanel
            if (msg.action === 'open') toggle(panel)
            else if (msg.action === 'set') panel.type(msg.id, msg.value)
            else if (msg.action === 'close') panel.close()
        } else if (msg.type === 'mapInfo') {
            // The map info panel's, for the tests: `open`, a field `set` (`field`, `value`, a flag's `bit`), `close`.
            if (msg.action === 'open') toggle(infoPanel)
            else if (msg.action === 'set') infoPanel.type(msg.field, msg.value, msg.bit)
            else if (msg.action === 'close') infoPanel.close()
        } else if (msg.type === 'showObject') {
            // An object by its id, of the first of `kinds` (KINDS' indexes) that has it.
            objectsPanel.showObject(msg.kinds, msg.id)
        } else if (msg.type === 'openTrigger') {
            // The Triggers panel on trigger `nth`: for the tests.
            openTrigger(msg.nth)
        } else if (msg.type === 'palette') {
            // The object palette searched (`search`), and what it shows
            // told back: for the tests. `kind` and `group` shown, `id`
            // picked, `end`: scrolled to its end.
            if (msg.kind !== undefined) pickTool('place', msg.kind)
            if (msg.group !== undefined) {
                paletteGroup.value = msg.group
                paletteGroup.onchange()
            }
            $('object-search').value = msg.search ?? ''
            $('object-search').oninput()
            if (msg.id) $('object-list').querySelector(`[data-key="${placing.kind}:${msg.id}"]`)?.click()
            if (msg.end) $('object-list').scrollTop = 1e9
            // What's clicked in it, by its selector; `over`: pointed at.
            for (const q of msg.click ?? []) document.querySelector(q)?.click()
            if (msg.over) document.querySelector(msg.over)?.onmouseenter()
            // The preview's mouse: each [event, its fields].
            for (const [name, init] of msg.preview ?? []) $('preview').dispatchEvent(new (name === 'wheel' ? WheelEvent : PointerEvent)(name, {bubbles: true, cancelable: true, ...init}))
            vscode.postMessage({
                type: 'palette',
                rows: [...$('object-list').querySelectorAll('.object')].map(r => ({key: r.dataset.key, hidden: r.classList.contains('hidden')})),
                more: $('object-hidden').hidden ? '' : $('object-hidden').textContent,
                groups: [...paletteGroup.options].map(o => o.textContent),
                preview: previewView,
                placing: {...placing, type: placeType, model: placeGhost?.model},
            })
        } else if (msg.type === 'object') {
            // The object editor's, for the tests: `open`, `kind` (`k`),
            // `pick` (`id`), a `field` typed (`field`, `level`, `value`),
            // `new` (based on the one picked), `delete`, `close`, `filter`
            // (`token`), `view`.
            if (msg.action === 'open') objectsPanel.open()
            else if (msg.action === 'kind') objectsPanel.showKind(msg.k)
            else if (msg.action === 'pick') objectsPanel.pick(msg.id)
            else if (msg.action === 'field') objectsPanel.type(msg.field, msg.level, msg.value)
            else if (msg.action === 'new') objectsPanel.newButton.onclick()
            else if (msg.action === 'copy') objectsPanel.copyButton.onclick()
            else if (msg.action === 'paste') objectsPanel.pasteButton.onclick()
            else if (msg.action === 'pickId') objectsPanel.pickId(msg.field, msg.level, msg.id)
            // The window of files of `field`: a `group`, a `search`, a file looked at (`look`).
            else if (msg.action === 'files') {
                objectsPanel.table.querySelector(`[data-key^="${msg.field}:"]`)?.closest('.obj-value-box, .obj-field')?.querySelector('.obj-pick')?.click()
                const box = objectsPanel.picker?.box
                setTimeout(() => {
                    const groups = box?.querySelector('select')
                    if (groups && msg.group) {
                        groups.value = msg.group
                        groups.onchange()
                    }
                    if (box && msg.search) {
                        box.querySelector('input').value = msg.search
                        box.querySelector('input').oninput()
                    }
                    if (msg.look) box?.querySelector(`[data-id="${CSS.escape(msg.look)}"]`)?.click()
                    vscode.postMessage({type: 'palette', rows: [...box?.querySelectorAll('[data-id]') ?? []].map(r => r.dataset.id), groups: [...groups?.options ?? []].map(o => o.textContent)})
                }, 6000)
            }
            else if (msg.action === 'delete') objectsPanel.deleteButton.onclick()
            else if (msg.action === 'close') objectsPanel.close()
            // A right click on an object of the list (`id`).
            else if (msg.action === 'context') objectsPanel.list.querySelector(`[data-id="${msg.id}"]`)?.dispatchEvent(new MouseEvent('contextmenu', {bubbles: true, cancelable: true}))
            else if (msg.action === 'raw') objectsPanel.setRaw(!!msg.on)
            // A filter's button pressed (`token`), the icon view's (`view`).
            else if (msg.action === 'filter') objectsPanel.filterBar.querySelector(`[data-token="${msg.token}"]`)?.onclick()
            else if (msg.action === 'view') objectsPanel.viewButton.onclick()
            // A model field's button (`field`: its id).
            else if (msg.action === 'model') objectsPanel.table.querySelector(`[data-field="${msg.field}"]`)?.closest('.obj-value-box')?.querySelector('button.obj-model')?.onclick()
        } else if (msg.type === 'sound') {
            // The Sounds tool's, for the tests: `new` of a `file`, `pick`
            // one (`index`), a `field` typed (a flag's `bit` checked or not),
            // `play`, `delete`.
            if (msg.action === 'new') {
                $('sound-new-file').value = msg.file
                $('sound-new').onclick()
            } else if (msg.action === 'pick') {
                $('sound-list').value = String(msg.index)
                $('sound-list').onchange()
            } else if (msg.action === 'field') {
                const f = SOUND_FIELDS.find(f => f.field === msg.field && (f.bit ?? 0) === (msg.bit ?? 0))
                if (f.bit) {
                    f.input.checked = !!msg.value
                    f.input.onchange()
                } else if (f.options) {
                    f.input.value = String(msg.value)
                    f.input.onchange()
                } else {
                    f.input.value = String(msg.value)
                    f.input.oninput()
                }
            } else if (msg.action === 'browse') {
                // The browser opened, searched, the first found taken.
                if ($('sound-browser').hidden) $('sound-browse').onclick()
                $('sound-browse-search').value = msg.search ?? ''
                showSoundFiles()
            } else if (msg.action === 'takeFirst') {
                $('sound-browse-list').querySelector('[data-file]')?.onclick()
            } else if (msg.action === 'play') $('sound-play').onclick()
            else if (msg.action === 'delete') $('sound-delete').onclick()
        } else if (msg.type === 'select') {
            // A thing picked by its file and index (`adds`: with those picked): for the tests.
            const t = {file: msg.file, index: msg.index}
            pickThings(msg.adds ? [t, ...picks()] : [t])
        } else if (msg.type === 'thingList') {
            // A list's input typed (`list`: `items:2`, `abilities:add`, `drops:new` ...): for the tests.
            const input = $('thing-lists').querySelector(`[data-list="${CSS.escape(msg.list)}"]`)
            if (input) {
                input.value = String(msg.value)
                ;(input.oninput ?? input.onchange)()
            }
        } else if (msg.type === 'thingField') {
            // A field of the thing picked typed (`scale_x` ...): for the tests.
            const f = SETTINGS.find(f => f.field === msg.field) ?? popupFields.find(f => f.name === msg.field)
            f.input.value = String(msg.value)
            f.input.oninput()
        } else if (msg.type === 'dblclick') {
            // A double click at a point of the view (-1 to 1, y up), as the
            // mouse's: two clicks, then the double click. For the tests.
            const r = canvas.getBoundingClientRect()
            const at = {clientX: r.left + (msg.x + 1) / 2 * r.width, clientY: r.top + (1 - msg.y) / 2 * r.height, bubbles: true}
            for (const detail of [1, 2]) canvas.dispatchEvent(new MouseEvent('click', {...at, detail}))
            canvas.dispatchEvent(new MouseEvent('dblclick', at))
        } else if (msg.type === 'resetHeight') {
            groundButtons.at(-1).click()
        } else if (msg.type === 'thingPopupObject') {
            // The thing's window's Object Editor button: for the tests.
            $('thing-popup-object').onclick?.()
        } else if (msg.type === 'tool') {
            // A tool picked, as its button does: for the tests.
            brush.tool = msg.tool === 'pathing' ? (brush.pathingOp || 'pathingReplace') : msg.tool
            if (isPathing(brush.tool)) brush.pathingOp = brush.tool
            showTools()
        } else if (msg.type === 'regionRename' && selectedRegion !== null) {
            send(encode.regionRename(selectedRegion, msg.name))
        } else if (msg.type === 'rotate' && selected) {
            turnPicked(msg.delta)
        } else if (msg.type === 'delete' && selected) {
            deletePicked()
        } else if (msg.type === 'save') {
            save()
        } else if (msg.type === 'testMap') {
            // Test Map, as its button: for the tests.
            $('test-map').onclick()
        } else if (msg.type === 'undo' || msg.type === 'redo') {
            send(encode[msg.type]())
        } else if (msg.type === 'unfocus' && focusedFrom) {
            Object.assign(camera, focusedFrom)
            focusedFrom = null
        } else if (msg.type === 'focusEffect' && objects) {
            // The camera close over the first thing whose model's path
            // has `path`, or has tails (`tails`), or ribbons (or else
            // tails): for the tests' pictures.
            const p = objects.particles
            const has = mi => (p.ribbons[mi]?.length ?? 0) > 0
            const tails = mi => (p.models[mi] ?? []).some(x => x.e.params[14] !== 0)
            const data = objects.instanceData ?? []
            const named = mi => !!msg.path && (objects.models[mi]?.path ?? '').toLowerCase().includes(msg.path.toLowerCase())
            const order = msg.path ? [named] : msg.tails ? [tails] : [has, tails]
            const mi = order.map(f => data.findIndex((d, i) => d.length && f(i))).find(i => i >= 0)
            if (mi !== undefined) {
                focusedFrom = {position: [...camera.position], distance: camera.distance, vertical: camera.vertical, horizontal: camera.horizontal}
                const d = data[mi]
                camera.position = [d[0], d[1], d[2] + 1]
                camera.pinned = true
                camera.distance = msg.distance ?? 8
                camera.vertical = -0.6
            }
            vscode.postMessage({type: 'focused', found: mi !== undefined, path: mi !== undefined ? objects.models[mi]?.path : ''})
        } else if (msg.type === 'flicker') {
            if (typeof msg.animate === 'boolean') {
                show.animate = msg.animate
                applyShow()
            }
            flicker = {want: msg.frames ?? 120, frames: [], watch: msg.watch, crops: []}
        } else if (msg.type === 'mapOpen') {
            mapPanel.open()
        } else if (msg.type === 'mapResize') {
            // As the panel's buttons do: for the tests.
            mapPanel.resize(msg.sides, msg.margins ?? null)
        } else if (msg.type === 'mapTiles') {
            send(encode.tiles(msg.ids, msg.to, msg.tileset))
        } else if (msg.type === 'tilePathing') {
            send(encode.tilePathing(msg.index, msg.forbids))
        } else if (msg.type === 'hours') {
            light.setHours(msg.hours, performance.now() / 1000)
            $('hours').value = String(msg.hours)
            keepView()
        } else if (msg.type === 'layout') {
            // The page's layout, measured: for the tests. `hover` (-1 to 1,
            // y up): the mouse there first; `help`: the controls' window
            // opened (true) or closed (false) first.
            if (msg.help !== undefined) showHelp(msg.help)
            // `click`: a button of the bar clicked (an id); `closeWindow`: the corner's close.
            if (msg.button) $(msg.button).click()
            if (msg.closeWindow) $('window-close').click()
            // `pan`: {steps, dx, dy, dt, game, outside}: a right drag of the view,
            // `steps` of (dx, dy) px each, `dt` seconds apart, as the mouse
            // does; where it looks after each (its height, the ground's
            // there). `outside`: let go where the page doesn't see it (the
            // next move without the button).
            let panned = null
            if (msg.pan) {
                const {steps, dx, dy, dt = 0, game = false, outside = false} = msg.pan
                camera.game = game
                const r = canvas.getBoundingClientRect()
                let x = r.left + r.width / 2, y = r.top + r.height / 2
                canvas.dispatchEvent(new MouseEvent('mousedown', {button: 2, clientX: x, clientY: y, bubbles: true}))
                panned = []
                for (let i = 0; i < steps; i++) {
                    x += dx
                    y += dy
                    window.dispatchEvent(new MouseEvent('mousemove', {clientX: x, clientY: y, buttons: 2}))
                    camera.update()
                    panned.push([camera.position[0], camera.position[1], camera.position[2], camera.heightAt(camera.position[0], camera.position[1])])
                }
                if (outside) {
                    window.dispatchEvent(new MouseEvent('mousemove', {clientX: x + 50, clientY: y, buttons: 0}))
                    const at = [...camera.position]
                    window.dispatchEvent(new MouseEvent('mousemove', {clientX: x + 300, clientY: y + 300, buttons: 0}))
                    panned.push([...at, camera.position[0] === at[0] && camera.position[1] === at[1] ? 1 : 0])
                } else window.dispatchEvent(new MouseEvent('mouseup', {button: 2}))
                camera.game = !!show.gameCamera
            }
            // `minimapDrag`: [button, from, to], each a point of the minimap (0 to 1, from its top left), pressed, moved, let go.
            if (msg.minimapDrag) {
                const [button, from, to] = msg.minimapDrag
                const b = minimap.getBoundingClientRect()
                const at = ([u, v]) => ({clientX: b.left + u * b.width, clientY: b.top + v * b.height, button, buttons: button === 0 ? 1 : 2, pointerId: 1, bubbles: true})
                minimap.dispatchEvent(new PointerEvent('pointerdown', at(from)))
                minimap.dispatchEvent(new PointerEvent('pointermove', at([(from[0] + to[0]) / 2, (from[1] + to[1]) / 2])))
                minimap.dispatchEvent(new PointerEvent('pointermove', at(to)))
                minimap.dispatchEvent(new PointerEvent('pointerup', at(to)))
            }
            // `drag`: the time's slider held and dragged there, the day going round.
            if (msg.drag !== undefined) {
                show.cycle = true
                applyShow()
                $('hours').dispatchEvent(new PointerEvent('pointerdown'))
                $('hours').value = String(msg.drag)
                $('hours').dispatchEvent(new Event('input'))
            }
            if (msg.hover) {
                const r = canvas.getBoundingClientRect()
                canvas.dispatchEvent(new MouseEvent('mousemove', {clientX: r.left + (msg.hover[0] + 1) / 2 * r.width, clientY: r.top + (1 - msg.hover[1]) / 2 * r.height}))
            }
            setTimeout(() => {
                const box = el => {
                    const r = $(el).getBoundingClientRect()
                    return {top: Math.round(r.top), bottom: Math.round(r.bottom), left: Math.round(r.left), right: Math.round(r.right)}
                }
                const bars = [...document.querySelectorAll('body > .bar')].map(b => ({className: b.className, ...box(b.querySelector('[id]').id)}))
                vscode.postMessage({type: 'layout', layout: {
                    bars, name: box('name'), meta: box('meta'), toggles: box('toggles'), view: box('view'), status: box('status'),
                    window: {width: window.innerWidth, height: window.innerHeight},
                    buffer: {width: canvas.width, height: canvas.height, dpr: window.devicePixelRatio || 1},
                    bar: [...document.querySelectorAll('.tool-bar button')].map(b => ({id: b.id, tip: b.dataset.tip, on: b.classList.contains('on'), text: b.textContent.trim(), icon: !!b.querySelector('i.fa-solid')})),
                    help: !$('help').hidden, cursor: $('cursor').textContent, hours: light.hours,
                    now: light.now(performance.now() / 1000, show.cycle), slider: Number($('hours').value),
                    panels: ['tools', 'map-panel'].map(id => getComputedStyle($(id)).boxSizing),
                    windows: WINDOWS.map(([p, button, root]) => ({button, open: p.isOpen, on: $(button).classList.contains('on'), ...box(root)})),
                    minimap: box('minimap'), camera: [...camera.position], minimapAt, panned, game: camera.game,
                    objButtons: [...document.querySelectorAll('#objects-panel .obj-tabs button, #objects-panel .obj-buttons button')].map(b => ({tip: b.dataset.tip, text: b.textContent.trim(), icon: !!b.querySelector('i.fa-solid')})),
                    trg: box('trg-root'), stage: box('view'), close: $('window-close').hidden ? null : box('window-close'),
                    hoursAfter: [...document.querySelectorAll('.tool-bar > *')].findIndex(e => e.classList.contains('hours')) > [...document.querySelectorAll('.tool-bar > *')].findIndex(e => e.id === 'toggles'),
                }})
                if (msg.drag !== undefined) window.dispatchEvent(new PointerEvent('pointerup'))
            }, 200)
        } else if (msg.type === 'show') {
            // Layers turned on or off, as the buttons do: for the tests.
            Object.assign(show, msg.show)
            applyShow()
        } else if (msg.type === 'click') {
            // A click at a point of the view (-1 to 1, y up), as the mouse
            // would: for the tests.
            pickAt(msg.x, msg.y, !!msg.shift)
        } else if (msg.type === 'restarted') {
            $('message').hidden = true
            send(encode.hello())
        }
    })
    $('reopen').onclick = () => {
        say('Opening…', '')
        vscode.postMessage({type: 'reopen'})
    }

    if (!gl) say('No WebGL 2', 'This VS Code can\'t draw the map: WebGL 2 isn\'t available.')
    else if (!terrain) {
        say('Can\'t draw', `The terrain's shaders don't compile here:\n${shaderError}`)
        vscode.postMessage({type: 'error', message: shaderError})
    }
    sayKeys()
    keyList.render()
    send(encode.hello())
})()
