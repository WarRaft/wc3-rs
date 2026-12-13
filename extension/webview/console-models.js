// @ts-check
'use strict'

/* global EditorObjects, EditorProtocol, EditorCamera */

/**
 * The models of the game's interface the Console and Frames views draw: the
 * unit's portrait, played through its model's camera, the clock, its frame
 * the time of day's, and those an FDF or the map's code names. Baked by the viewer's process (`editor/src/sprites.rs`),
 * drawn with the World Editor's renderer on a canvas of its own and put
 * on the page's (`fdf-view.js`) where the console has them. Each as
 * Game.dll 1.26a draws it: `../UI/README.md`, "The portrait and the clock",
 * "Models in an FDF".
 */
const ConsoleModels = (() => {
    const {mat4} = /** @type {any} */ (EditorCamera)
    /** The portrait's viewport's sides, the camera's field of view's share of it. */
    const ASPECT = 0.09 / 0.0856
    /** The clock's part of the screen: what its models cover. */
    const CLOCK = [0.3, 0.46, 0.5, 0.6]

    const rgb = (/** @type {number | number[]} */ v) => typeof v === 'number' ? [v, v, v] : v
    /** A light's uniforms, as `EditorLight`'s `apply` gives them. */
    const lit = (/** @type {number[]} */ sun, /** @type {number | number[]} */ diffuse, /** @type {number | number[]} */ ambient) => ({
        apply(/** @type {WebGL2RenderingContext} */ gl, /** @type {any} */ u) {
            gl.uniform1i(u.u_daylight, 1)
            gl.uniform3fv(u.u_sun, sun)
            gl.uniform3fv(u.u_diffuse, rgb(diffuse))
            gl.uniform3fv(u.u_ambient, rgb(ambient))
            gl.uniform1i(u.u_fog, 0)
        },
    })
    const long = Math.hypot(-1, 0.8, -1)
    const PORTRAIT_LIGHT = lit([-1 / long, 0.8 / long, -1 / long], 1, 0.33)
    const UNLIT = lit([0, 0, -1], 0, 1)
    /** A map's own frames': nothing lights them, what light falls on is black. */
    const DARK = lit([0, 0, -1], 0, 0)
    /** The one code sets (`FrameSetLight`), or the game's. */
    const lightOf = (/** @type {any} */ d, /** @type {any} */ games) => d.light ? lit(norm(d.light.along), d.light.color, d.light.ambient) : games
    const SCREEN = [0, 0, 0.8, 0.6]
    /** How far particles may go from a model's extents, in the screen's units. */
    const FLY = 0.05

    const sub = (/** @type {number[]} */ a, /** @type {number[]} */ b) => a.map((v, i) => v - b[i])
    const norm = (/** @type {number[]} */ a) => { const l = Math.hypot(...a) || 1; return a.map(v => v / l) }
    const cross = (/** @type {number[]} */ a, /** @type {number[]} */ b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]

    class Models {
        /**
         * @param {(m: any) => void} post to the extension
         * @param {(rects: number[][]) => void} again the screen's parts drawn again
         */
        constructor(post, again) {
            this.post = post
            this.again = again
            this.hour = 12
            this.canvas = document.createElement('canvas')
            this.gl = /** @type {WebGL2RenderingContext} */ (this.canvas.getContext('webgl2', {antialias: true, alpha: true, premultipliedAlpha: true}))
            /** Each sprite now (`portrait`, `clock`, an FDF's by its frame's key): what's asked, what's shown.
             * @type {Map<string, {draw: any, key: string, shown: any, objects: any, rect: any}>} */
            this.sprites = new Map()
            const tick = () => {
                requestAnimationFrame(tick)
                const rects = [...this.sprites.values()].filter(s => s.shown?.plays && s.rect && !(s.shown.info.once && s.shown.over)).map(s => s.rect)
                if (rects.length) this.again(rects)
            }
            if (this.gl) requestAnimationFrame(tick)
        }

        /** The console's frames now: their models asked (all `anew`, or those that are others). */
        set(/** @type {any[]} */ nodes, anew = false) {
            if (!this.gl) return
            const draws = nodes.map(n => n.draw).filter(d => d?.kind === 'model' && d.sprite)
            for (const [name, s] of this.sprites) if (!draws.some(d => key(d) === name)) {
                this.drop(s)
                this.sprites.delete(name)
            }
            for (const d of draws) {
                const s = this.sprites.get(key(d))
                // An FDF's: only what the model is baked by is another's.
                const same = (/** @type {any} */ a) => JSON.stringify(d.sprite === 'model' ? [a.file, a.camera, a.part, a.still] : {...a, light: null})
                if (s && !anew && same(s.draw) === same(d)) {
                    s.draw = d
                    continue
                }
                // The one before stays until this one's here, unless it's another's.
                if (s && s.draw.file !== d.file) this.drop(s)
                this.ask(d, 0)
            }
        }

        setHour(/** @type {number} */ hour) {
            this.hour = Math.min(24, Math.max(0, hour || 0))
            const s = this.sprites.get('clock')
            if (s) this.ask(s.draw, 0)
        }

        /** The model of `draw` asked, its animation the `variant`th that fits. */
        ask(/** @type {any} */ draw, /** @type {number} */ variant) {
            const s = this.sprites.get(key(draw)) ?? {draw, key: '', shown: null, objects: new (/** @type {any} */ (EditorObjects)).Objects(this.gl), rect: null}
            s.draw = draw
            s.key = `${++asked}`
            this.sprites.set(key(draw), s)
            if (draw.sprite === 'model') return this.post({type: 'sprite', key: s.key, sprite: 'model', file: draw.file, props: draw.still ? ['still'] : [], variant: draw.camera ?? '', hour: draw.part ?? ''})
            this.post({type: 'sprite', key: s.key, variant, hour: this.hour, sprite: draw.sprite, file: draw.file, props: draw.props, player: draw.player})
        }

        drop(/** @type {any} */ s) {
            s.objects.clear()
            s.shown = null
        }

        /** The extension's answer. */
        got(/** @type {any} */ {key, info, model}) {
            const s = [...this.sprites.values()].find(s => s.key === key)
            // An older one's.
            if (!s) return
            this.drop(s)
            s.error = info.error
            if (!model) return
            const {objects} = s
            const msg = /** @type {any} */ (EditorProtocol).decode(/** @type {any} */ (EditorProtocol).KIND.OBJECTS, model)
            objects.set(msg)
            objects.setInstances(msg.models.map((/** @type {any} */ m) => m.instances))
            objects.animate = true
            s.shown = {objects, info, start: performance.now(), asked: false, plays: s.draw.sprite !== 'clock' && info.plays !== false, over: false}
            if (s.draw.sprite === 'model') return this.again([this.region(s.draw, info, s.rect ?? SCREEN)])
            // Drawn where it is: the clock stands still, only its hour is another.
            this.again([s.draw.sprite === 'clock' ? CLOCK : s.rect ?? CLOCK])
        }

        /** What's known of an FDF's: its model's information, or why it isn't here. */
        about(/** @type {any} */ d) {
            const s = this.sprites.get(key(d))
            return s?.shown?.info ?? (s?.error ? {error: s.error} : null)
        }

        /** An FDF's played from its start. */
        replay(/** @type {any} */ d) {
            const s = this.sprites.get(key(d))
            if (s?.shown?.plays) Object.assign(s.shown, {start: performance.now(), over: false})
        }

        /** What an FDF's model may cover: its viewport's, no camera's its
         * extents' from its frame's corner. */
        region(/** @type {any} */ d, /** @type {any} */ info, /** @type {number[]} */ rect) {
            const view = d.view ?? SCREEN
            if (info.camera) return view
            const far = info.emits ? FLY : 0.002
            const [x, y] = rect
            return [
                Math.max(view[0], x + info.min[0] * d.scale - far), Math.max(view[1], y + info.min[1] * d.scale - far),
                Math.min(view[2], x + info.max[0] * d.scale + far), Math.min(view[3], y + info.max[1] * d.scale + far),
            ]
        }

        /**
         * The sprite `d` put on `g` at `rect`, `scale` pixels a unit; false
         * when it isn't here.
         */
        draw(/** @type {CanvasRenderingContext2D} */ g, /** @type {any} */ d, /** @type {number[]} */ rect, /** @type {number} */ scale) {
            const s = this.sprites.get(key(d))
            if (!s) return false
            const named = d.sprite === 'model'
            s.rect = named && s.shown ? this.region(d, s.shown.info, rect) : rect
            if (!s.shown) return false
            const [l, b, r, t] = d.sprite === 'clock' ? CLOCK : s.rect
            if (r <= l || t <= b) return true
            const [px, py] = [Math.round(l * scale), Math.round((0.6 - t) * scale)]
            const [w, h] = [Math.max(1, Math.round(r * scale) - px), Math.max(1, Math.round((0.6 - b) * scale) - py)]
            const gl = this.gl
            if (this.canvas.width < w) this.canvas.width = w
            if (this.canvas.height < h) this.canvas.height = h
            gl.viewport(0, 0, w, h)
            gl.enable(gl.SCISSOR_TEST)
            gl.scissor(0, 0, w, h)
            gl.clearColor(0, 0, 0, 1)
            gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT)
            let time = (performance.now() - s.shown.start) / 1000
            if (d.sprite === 'clock') {
                // Over what's drawn already: its glows add to it.
                this.under(g.canvas, px, py, w, h)
                this.clock(s.shown, time)
            } else if (named) {
                this.under(g.canvas, px, py, w, h)
                // Played once, then as it ended.
                if (s.shown.info.once && time >= s.shown.info.seconds) {
                    s.shown.over = true
                    time = s.shown.info.seconds - 0.5 / s.shown.info.fps
                }
                this.named(s.shown, d, rect, s.rect, time)
            } else {
                this.portrait(s, time)
            }
            gl.disable(gl.SCISSOR_TEST)
            // All of it covers: what the blending made of the alpha is nothing.
            gl.colorMask(false, false, false, true)
            gl.clear(gl.COLOR_BUFFER_BIT)
            gl.colorMask(true, true, true, true)
            g.drawImage(this.canvas, 0, this.canvas.height - h, w, h, px, py, w, h)
            return true
        }

        portrait(/** @type {any} */ s, /** @type {number} */ time) {
            const {objects, info} = s.shown
            const c = info.camera
            if (info.variants.length > 1 && time >= info.seconds && !s.shown.asked) {
                // Its animation over: another of them, the rarer the seldomer.
                s.shown.asked = true
                const weights = info.variants.map((/** @type {any} */ v) => 1 / (1 + v.rarity))
                let at = Math.random() * weights.reduce((/** @type {number} */ a, /** @type {number} */ b) => a + b, 0)
                this.ask(s.draw, Math.max(0, weights.findIndex((/** @type {number} */ v) => (at -= v) < 0)))
            }
            if (c) this.through(s.shown, c, ASPECT, 1, time, lightOf(s.draw, PORTRAIT_LIGHT))
        }

        /** A model looked at by its camera, in a viewport `aspect` wide for its height. */
        through(/** @type {any} */ {objects, info}, /** @type {any} */ c, /** @type {number} */ aspect, /** @type {number} */ size, /** @type {number} */ time, /** @type {any} */ light, alpha = 1, /** @type {number[] | undefined} */ colour = undefined) {
            const [eye, target, roll] = c.at[Math.floor(time * info.fps) % c.at.length]
            const forward = norm(sub(target, eye))
            const side = norm(cross(forward, [0, 0, 1]))
            const above = cross(side, forward)
            const up = above.map((v, i) => v * Math.cos(roll) + side[i] * Math.sin(roll))
            const right = cross(forward, up)
            // The camera's angle is the diagonal's, shared out as an angle.
            const mvp = mat4.multiply(mat4.multiply(mat4.perspective(c.fov / Math.hypot(1, aspect), aspect, Math.max(c.near, 0.1), Math.max(c.far, c.near + 1)), mat4.lookAt(eye, target, up)), scaled(size))
            objects.draw(mvp, time, {right, up, forward, view: forward, eye, alpha, colour, particles: 1 / size}, light)
        }

        /** An FDF's: through its camera over its viewport, else its origin
         * at its frame's bottom left corner, a unit the screen's. */
        named(/** @type {any} */ shown, /** @type {any} */ d, /** @type {number[]} */ rect, /** @type {number[]} */ region, /** @type {number} */ time) {
            const [l, b, r, t] = region
            if (shown.info.camera) return this.through(shown, shown.info.camera, (r - l) / (t - b), d.scale, time, lightOf(d, DARK), d.alpha, d.tint)
            // SpriteScale moves its particles apart, doesn't make them bigger.
            const s = d.scale
            const mvp = new Float32Array([2 * s / (r - l), 0, 0, 0, 0, 2 * s / (t - b), 0, 0, 0, 0, -0.002 * s, 0, (2 * rect[0] - r - l) / (r - l), (2 * rect[1] - t - b) / (t - b), 0, 1])
            shown.objects.draw(mvp, time, {right: [1, 0, 0], up: [0, 1, 0], forward: [0, 0, -1], view: [0, 0, -1], eye: [0, 0, 500], alpha: d.alpha, colour: d.tint, particles: 1 / s}, lightOf(d, DARK))
        }

        clock(/** @type {any} */ {objects}, /** @type {number} */ time) {
            // The model's place is the screen's, in its units; the nearer the greater its z.
            const [l, b, r, t] = CLOCK
            const mvp = new Float32Array([2 / (r - l), 0, 0, 0, 0, 2 / (t - b), 0, 0, 0, 0, -0.002, 0, -(r + l) / (r - l), -(t + b) / (t - b), 0, 1])
            objects.draw(mvp, time, {right: [1, 0, 0], up: [0, 1, 0], forward: [0, 0, -1], view: [0, 0, -1], eye: [0.4, 0.3, 500]}, UNLIT)
        }

        /** A part of the page's canvas put under what's drawn next. */
        under(/** @type {HTMLCanvasElement} */ from, /** @type {number} */ px, /** @type {number} */ py, /** @type {number} */ w, /** @type {number} */ h) {
            const gl = this.gl
            if (!this.back) {
                const shader = (/** @type {number} */ kind, /** @type {string} */ text) => {
                    const s = /** @type {WebGLShader} */ (gl.createShader(kind))
                    gl.shaderSource(s, text)
                    gl.compileShader(s)
                    return s
                }
                const program = /** @type {WebGLProgram} */ (gl.createProgram())
                gl.attachShader(program, shader(gl.VERTEX_SHADER, '#version 300 es\nout vec2 uv;\nvoid main() { uv = vec2(gl_VertexID & 1, gl_VertexID >> 1); gl_Position = vec4(uv * 2.0 - 1.0, 0.0, 1.0); }'))
                gl.attachShader(program, shader(gl.FRAGMENT_SHADER, '#version 300 es\nprecision mediump float;\nuniform sampler2D t;\nin vec2 uv;\nout vec4 c;\nvoid main() { c = vec4(texture(t, vec2(uv.x, 1.0 - uv.y)).rgb, 1.0); }'))
                gl.linkProgram(program)
                const cut = document.createElement('canvas')
                this.back = {program, texture: gl.createTexture(), vao: gl.createVertexArray(), cut, g: /** @type {CanvasRenderingContext2D} */ (cut.getContext('2d'))}
            }
            const {program, texture, vao, cut, g} = this.back
            if (cut.width !== w) cut.width = w
            if (cut.height !== h) cut.height = h
            g.drawImage(from, px, py, w, h, 0, 0, w, h)
            gl.useProgram(program)
            gl.bindVertexArray(vao)
            gl.activeTexture(gl.TEXTURE0)
            gl.bindTexture(gl.TEXTURE_2D, texture)
            gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, cut)
            for (const k of [gl.TEXTURE_MIN_FILTER, gl.TEXTURE_MAG_FILTER]) gl.texParameteri(gl.TEXTURE_2D, k, gl.NEAREST)
            for (const k of [gl.TEXTURE_WRAP_S, gl.TEXTURE_WRAP_T]) gl.texParameteri(gl.TEXTURE_2D, k, gl.CLAMP_TO_EDGE)
            gl.disable(gl.DEPTH_TEST)
            gl.disable(gl.BLEND)
            gl.disable(gl.CULL_FACE)
            gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4)
            gl.bindVertexArray(null)
        }
    }

    /** A sprite's name among them. */
    const key = (/** @type {any} */ d) => d.key === undefined ? d.sprite : `model ${d.key}`
    const scaled = (/** @type {number} */ s) => new Float32Array([s, 0, 0, 0, 0, s, 0, 0, 0, 0, s, 0, 0, 0, 0, 1])
    let asked = 0
    return Models
})()
