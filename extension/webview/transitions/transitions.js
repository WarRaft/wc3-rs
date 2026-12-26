// @ts-check
'use strict'

/**
 * Screen Transitions (`transitions.js` of the extension): the cards of all
 * the transitions, each a picture of its own moment (`preview`), playing
 * under the mouse; the one picked played over and over from one picture of
 * the game to another; its parameters; its script (the extension's: asked
 * for as it's set). Shaders by WebGL 2, as gl-transitions' own site: one
 * context draws every picture, copied to the page's canvases.
 */
;(() => {
    const vscode = /** @type {any} */ (window).acquireVsCodeApi()
    const $ = (/** @type {string} */ id) => /** @type {any} */ (document.getElementById(id))
    const [W, H] = [1200, 650]
    const [CARD_W, CARD_H] = [240, 130]
    /** What the picture stays still before and after, seconds. */
    const STILL = 0.6
    /** @typedef {{name: string, kind: string | null, type: string, whole: boolean, default: number[], min: number | null, max: number | null, step: number | null, description: string | null}} Param */
    /** @typedef {{name: string, author: string, license: string, description: string | null, tags: string[], preview: number, textures: string[], params: Param[], glsl: string}} Transition */

    /** What went wrong in the page, on it. */
    const failed = (/** @type {any} */ e) => {
        $('said').dataset.code = '1'
        $('said').textContent = String(e?.message ?? e)
    }
    window.addEventListener('error', e => failed(e.error ?? e.message))
    window.addEventListener('unhandledrejection', e => failed(e.reason))

    /** @type {Transition[]} */
    let list = []
    /** @type {Transition} */
    let picked
    /** Set by the user, by the transition: its parameters' values (a colour 0 to 255, a texture's path). @type {Record<string, Record<string, any>>} */
    let set = {}
    let seconds = 1
    let playing = true
    let progress = 0
    let since = 0

    const canvas = Object.assign(document.createElement('canvas'), {width: W, height: H})
    const gl = /** @type {WebGL2RenderingContext} */ (canvas.getContext('webgl2', {preserveDrawingBuffer: true, premultipliedAlpha: false}))
    /** @type {Record<string, WebGLTexture>} */
    const pictures = {}
    /** The map's textures by path: a texture; a string: why not; null: asked. @type {Map<string, WebGLTexture | string | null>} */
    const files = new Map()

    function texture(/** @type {TexImageSource} */ image) {
        const t = gl.createTexture()
        gl.bindTexture(gl.TEXTURE_2D, t)
        gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, true)
        gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, image)
        for (const [k, v] of [[gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE], [gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE], [gl.TEXTURE_MIN_FILTER, gl.LINEAR], [gl.TEXTURE_MAG_FILTER, gl.LINEAR]]) gl.texParameteri(gl.TEXTURE_2D, k, v)
        return t
    }

    /** A picture's bytes as a texture (a bitmap isn't turned by UNPACK_FLIP_Y: a canvas is). */
    async function textureOf(/** @type {Uint8Array} */ bytes, type = '') {
        const image = await createImageBitmap(new Blob([/** @type {any} */ (bytes)], {type}))
        const c = Object.assign(document.createElement('canvas'), {width: image.width, height: image.height})
        c.getContext('2d')?.drawImage(image, 0, 0)
        return texture(c)
    }

    /** The gradient wc3-run takes where no texture is given: lighter to the right (red), down (green). */
    function ramp() {
        const n = 256
        const data = new ImageData(n, n)
        for (let y = 0; y < n; y++) for (let x = 0; x < n; x++) data.data.set([x, y, 128, 255], (y * n + x) * 4)
        return texture(data)
    }

    const VERTEX = '#version 300 es\nin vec2 at; out vec2 _uv; void main() { _uv = at * .5 + .5; gl_Position = vec4(at, 0., 1.); }'
    /** @type {Map<string, {program: WebGLProgram, at: Record<string, WebGLUniformLocation | null>} | string>} */
    const programs = new Map()

    function program(/** @type {Transition} */ t) {
        const had = programs.get(t.name)
        if (had) return had
        const made = /** @type {WebGLProgram} */ (gl.createProgram())
        const source = `#version 300 es
precision highp float; precision highp int;
in vec2 _uv; out vec4 _color;
uniform sampler2D _from, _to; uniform float progress, ratio;
vec4 getFromColor(vec2 uv) { return texture(_from, uv); }
vec4 getToColor(vec2 uv) { return texture(_to, uv); }
${t.glsl}
void main() { _color = transition(_uv); }`
        for (const [kind, text] of /** @type {[number, string][]} */ ([[gl.VERTEX_SHADER, VERTEX], [gl.FRAGMENT_SHADER, source]])) {
            const s = /** @type {WebGLShader} */ (gl.createShader(kind))
            gl.shaderSource(s, text)
            gl.compileShader(s)
            gl.attachShader(made, s)
            gl.deleteShader(s)
        }
        gl.bindAttribLocation(made, 0, 'at')
        gl.linkProgram(made)
        /** @type {any} */
        let p
        if (gl.getProgramParameter(made, gl.LINK_STATUS)) {
            const at = Object.fromEntries(['_from', '_to', 'progress', 'ratio', ...t.params.map(p => p.name), ...t.textures].map(n => [n, gl.getUniformLocation(made, n)]))
            p = {program: made, at}
        } else {
            p = (gl.getAttachedShaders(made) ?? []).map(s => gl.getShaderInfoLog(s)).join('\n').trim() || gl.getProgramInfoLog(made) || 'its shader isn\'t made'
            gl.deleteProgram(made)
        }
        programs.set(t.name, p)
        return p
    }

    /** A card's shader let go: only the ones played are kept. */
    function letGo(/** @type {Transition} */ t) {
        const p = programs.get(t.name)
        if (!p || typeof p === 'string' || t === picked || t === over) return
        gl.deleteProgram(p.program)
        programs.delete(t.name)
    }

    /** What a parameter is: set, else its default (a colour 0 to 255). */
    const valueOf = (/** @type {Transition} */ t, /** @type {Param} */ p) => set[t.name]?.[p.name] ?? initial(p)
    const initial = (/** @type {Param} */ p) => p.kind === 'color' ? [...p.default, 1].slice(0, 4).map(x => Math.round(x * 255)) : p.kind === 'vector' ? p.default : p.kind ? p.default[0] : p.default

    /** One moment of a transition drawn, as large as asked: whether it was. */
    function draw(/** @type {Transition} */ t, /** @type {number} */ at, w = W, h = H) {
        const p = program(t)
        if (typeof p === 'string') return p
        gl.viewport(0, 0, w, h)
        gl.useProgram(p.program)
        const bind = (/** @type {number} */ unit, /** @type {string} */ name, /** @type {WebGLTexture} */ tex) => {
            gl.activeTexture(gl.TEXTURE0 + unit)
            gl.bindTexture(gl.TEXTURE_2D, tex)
            gl.uniform1i(p.at[name], unit)
        }
        bind(0, '_from', pictures.from)
        bind(1, '_to', pictures.to)
        t.textures.forEach((n, i) => {
            const file = files.get(set[t.name]?.[n] ?? '')
            bind(2 + i, n, file && typeof file !== 'string' ? file : pictures.ramp)
        })
        gl.uniform1f(p.at.progress, at)
        gl.uniform1f(p.at.ratio, W / H)
        for (const q of t.params) {
            const l = p.at[q.name]
            if (!l) continue
            let v = [valueOf(t, q)].flat().map(Number)
            if (q.kind === 'color') v = v.map(x => x / 255)
            const n = {float: 1, int: 1, bool: 1}[q.type] ?? Number(q.type.at(-1))
            v = v.slice(0, n)
            const g = /** @type {any} */ (gl)
            g[`uniform${n}${/^(i|bool)/.test(q.type) ? 'i' : 'f'}v`](l, v)
        }
        gl.drawArrays(gl.TRIANGLES, 0, 3)
        return ''
    }

    /** The drawn picture (`draw`'s size) onto a canvas of the page, over black, as the game shows it. */
    function copy(/** @type {HTMLCanvasElement} */ to, w = W, h = H) {
        const g = /** @type {CanvasRenderingContext2D} */ (to.getContext('2d'))
        g.fillStyle = '#000'
        g.fillRect(0, 0, to.width, to.height)
        g.drawImage(canvas, 0, H - h, w, h, 0, 0, to.width, to.height)
    }

    // The cards.

    /** @type {Map<Transition, HTMLElement>} */
    const cards = new Map()
    /** Seen, and not drawn yet. @type {Set<Transition>} */
    const waiting = new Set()
    /** @type {Transition | null} */
    let over = null
    let overSince = 0
    const seen = new IntersectionObserver(entries => {
        for (const e of entries) {
            const t = /** @type {Transition} */ (/** @type {any} */ (e.target).transition)
            const drawn = /** @type {HTMLElement} */ (e.target).dataset.drawn
            if (e.isIntersecting && !drawn) waiting.add(t)
            else waiting.delete(t)
        }
    }, {root: $('cards'), rootMargin: '200px'})

    const cardCanvas = (/** @type {Transition} */ t) => /** @type {HTMLCanvasElement} */ (cards.get(t)?.querySelector('canvas'))
    function drawCard(/** @type {Transition} */ t, /** @type {number} */ at) {
        const wrong = draw(t, at, CARD_W, CARD_H)
        if (!wrong) copy(cardCanvas(t), CARD_W, CARD_H)
        const card = /** @type {HTMLElement} */ (cards.get(t))
        card.dataset.drawn = '1'
        if (wrong) card.dataset.more = wrong
    }

    function makeCards() {
        for (const t of list) {
            const card = document.createElement('button')
            card.className = 'card'
            card.dataset.tip = t.name
            if (t.description) card.dataset.more = t.description
            card.append(Object.assign(document.createElement('canvas'), {width: CARD_W, height: CARD_H}), Object.assign(document.createElement('span'), {textContent: t.name}))
            card.onclick = () => pick(t)
            card.onmouseenter = () => {
                over = t
                overSince = performance.now()
            }
            card.onmouseleave = () => {
                if (over === t) over = null
                drawCard(t, t.preview)
                letGo(t)
            }
            Object.assign(card, {transition: t})
            cards.set(t, card)
            $('cards').append(card)
            seen.observe(card)
        }
        const tags = new Map()
        for (const t of list) for (const g of t.tags) tags.set(g, (tags.get(g) ?? 0) + 1)
        $('tag').append(new Option(`All tags`, ''), ...[...tags].filter(([, n]) => n > 1).sort((a, b) => b[1] - a[1] || (a[0] < b[0] ? -1 : 1)).map(([g, n]) => new Option(`${g} (${n})`, g)))
    }

    function filter() {
        const words = $('search').value.toLowerCase().split(/\s+/).filter(Boolean)
        const tag = $('tag').value
        let n = 0
        for (const [t, card] of cards) {
            const text = `${t.name} ${t.description ?? ''} ${t.tags.join(' ')}`.toLowerCase()
            const shown = words.every((/** @type {string} */ w) => text.includes(w)) && (!tag || t.tags.includes(tag))
            card.hidden = !shown
            if (shown) n++
        }
        $('cards').scrollTop = 0
        $('count').textContent = n === list.length ? `${n}` : `${n} of ${list.length}`
    }

    // The one picked.

    function pick(/** @type {Transition} */ t) {
        const was = picked
        picked = t
        if (was) {
            cards.get(was)?.classList.remove('picked')
            letGo(was)
        }
        cards.get(t)?.classList.add('picked')
        $('name').textContent = t.name
        $('about').textContent = t.description ?? ''
        $('by').innerHTML = `${esc(t.author)}, ${esc(t.license)}. <a href="https://gl-transitions.com/editor/${encodeURIComponent(t.name)}">gl-transitions.com</a>`
        fields()
        play()
        changed()
    }

    function play() {
        playing = true
        since = performance.now()
        $('play').innerHTML = '<i class="fa-solid fa-pause"></i>'
        $('play').dataset.tip = 'Pause'
    }

    function pause() {
        playing = false
        $('play').innerHTML = '<i class="fa-solid fa-play"></i>'
        $('play').dataset.tip = 'Play'
    }

    /** The values set, without those at their defaults. */
    function put(/** @type {string} */ name, /** @type {any} */ value) {
        const mine = set[picked.name] ??= {}
        const p = picked.params.find(p => p.name === name)
        if (value === '' || p && JSON.stringify(value) === JSON.stringify(initial(p))) delete mine[name]
        else mine[name] = value
        if (!Object.keys(mine).length) delete set[picked.name]
        changed()
    }

    function fields() {
        $('params').replaceChildren(...picked.params.filter(p => p.kind).map(field), ...picked.textures.map(file))
        $('seconds').value = $('seconds-slider').value = String(seconds)
    }

    function row(/** @type {string} */ name, /** @type {string | null} */ more) {
        const el = document.createElement('div')
        el.className = 'param'
        el.innerHTML = `<div class="label"><span>${esc(name)}</span></div><div class="value"></div>${more ? `<div class="more">${esc(more)}</div>` : ''}`
        return {el, label: /** @type {HTMLElement} */ (el.children[0]), value: /** @type {HTMLElement} */ (el.children[1])}
    }

    /** A parameter's row: a slider by its range and a number, for each of its parts. */
    function field(/** @type {Param} */ p) {
        const {el, label, value} = row(p.name, p.description)
        const now = () => valueOf(picked, p)
        const input = (/** @type {Record<string, any>} */ o) => Object.assign(document.createElement('input'), o)
        if (p.kind === 'boolean') {
            const on = input({type: 'checkbox', checked: !!now()})
            on.onchange = () => put(p.name, on.checked ? 1 : 0)
            label.append(on)
            value.remove()
            return el
        }
        if (p.kind === 'color') {
            const hex = (/** @type {number[]} */ v) => `#${v.slice(0, 3).map(x => x.toString(16).padStart(2, '0')).join('')}`
            const color = input({type: 'color', value: hex(now())})
            const alpha = input({type: 'range', min: 0, max: 255, step: 1, value: now()[3], title: 'Alpha'})
            const said = input({type: 'number', min: 0, max: 255, step: 1, value: now()[3], title: 'Alpha'})
            const go = () => put(p.name, [1, 3, 5].map(i => parseInt(color.value.slice(i, i + 2), 16)).concat(Number(alpha.value)))
            color.oninput = go
            alpha.oninput = () => {
                said.value = alpha.value
                go()
            }
            said.onchange = () => {
                alpha.value = said.value
                said.value = alpha.value
                go()
            }
            value.append(color, ...(p.type === 'vec4' ? [alpha, said] : []))
            return el
        }
        const parts = [now()].flat()
        const {min, max} = p
        const bounded = min !== null && max !== null
        const step = p.whole ? 1 : p.step ?? (bounded ? Number(((max - min) / 200).toPrecision(1)) : 0.01)
        const rows = parts.map((_, i) => i && bounded ? value.parentElement?.appendChild(Object.assign(document.createElement('div'), {className: 'value'})) : value)
        parts.forEach((x, i) => {
            const at = parts.length > 1 ? {title: i ? 'y' : 'x'} : {}
            // `any`: a value typed finer than the slider's step isn't an error.
            const number = input({type: 'number', step: p.whole ? 1 : 'any', value: x, ...(bounded ? {min, max} : {}), ...at})
            const slider = bounded ? input({type: 'range', min, max, step, value: x, ...at}) : null
            const go = (/** @type {number} */ v) => {
                parts[i] = v
                put(p.name, parts.length > 1 ? [...parts] : v)
            }
            if (slider) slider.oninput = () => {
                number.value = slider.value
                go(Number(slider.value))
            }
            number.onchange = () => {
                let v = Number(number.value) || 0
                if (bounded) v = Math.min(max, Math.max(min, v))
                if (p.whole) v = Math.round(v)
                number.value = String(v)
                if (slider) slider.value = String(v)
                go(v)
            }
            rows[i]?.append(...(slider ? [slider] : []), number)
        })
        // Its parts' rows before what it does.
        const more = el.querySelector('.more')
        if (more) el.append(more)
        return el
    }

    /** A texture's row: its path in the map or the game. */
    function file(/** @type {string} */ name) {
        const {el, value} = row(name, 'A texture of the map or the game; none: a plain gradient')
        const path = Object.assign(document.createElement('input'), {type: 'text', value: set[picked.name]?.[name] ?? '', placeholder: 'Textures\\MyWipe.blp', spellcheck: false})
        const said = Object.assign(document.createElement('div'), {className: 'bad'})
        const show = () => {
            const f = files.get(path.value)
            said.textContent = typeof f === 'string' ? f : ''
        }
        path.onchange = () => {
            path.value = path.value.trim()
            put(name, path.value)
            ask(path.value)
            show()
        }
        value.append(path)
        el.append(said)
        ask(path.value)
        Object.assign(el, {show})
        el.classList.add('file')
        show()
        return el
    }

    function ask(/** @type {string} */ path) {
        if (!path || files.has(path)) return
        files.set(path, null)
        vscode.postMessage({type: 'texture', path})
    }

    // The script, asked for as it's set.
    let asked = 0
    let timer = 0
    function changed() {
        clearTimeout(timer)
        timer = window.setTimeout(() => {
            vscode.postMessage({type: 'code', n: ++asked, asked: {name: picked.name, seconds, params: set[picked.name] ?? {}, language: $('language').value}})
            vscode.postMessage({type: 'keep', kept: {name: picked.name, seconds, set}})
        }, 120)
    }

    // The frames: the one picked, the card under the mouse, a card or two
    // seen for the first time.
    function frame(/** @type {number} */ now) {
        requestAnimationFrame(frame)
        if (playing) {
            const t = (now - since) / 1000
            const whole = seconds + 2 * STILL
            if (t > whole) since = now
            progress = Math.min(1, Math.max(0, (t % whole - STILL) / Math.max(seconds, 0.001)))
            $('progress').value = String(progress)
        }
        const wrong = draw(picked, progress)
        if (!wrong) copy($('screen'))
        if (!$('said').dataset.code) $('said').textContent = wrong
        if (over) drawCard(over, Math.min(1, (now - overSince) / 1000 % 1.4))
        const end = performance.now() + 8
        for (const t of waiting) {
            waiting.delete(t)
            drawCard(t, t.preview)
            letGo(t)
            if (performance.now() > end) break
        }
    }

    $('search').oninput = $('tag').onchange = filter
    $('language').onchange = changed
    $('play').onclick = () => {
        if (!playing) return play()
        pause()
    }
    $('progress').oninput = () => {
        pause()
        progress = Number($('progress').value)
    }
    const time = (/** @type {string} */ value) => {
        seconds = Math.min(60, Math.max(0, Number(value) || 0))
        $('seconds').value = $('seconds-slider').value = String(seconds)
        changed()
    }
    $('seconds').onchange = () => time($('seconds').value)
    $('seconds-slider').oninput = () => time($('seconds-slider').value)
    $('reset').onclick = () => {
        delete set[picked.name]
        fields()
        changed()
    }
    $('copy').onclick = () => vscode.postMessage({type: 'copy', text: $('code').textContent})
    $('insert').onclick = () => vscode.postMessage({type: 'insert', text: $('code').textContent})

    window.addEventListener('message', async ({data: m}) => {
        switch (m.type) {
            case 'list': {
                list = m.list
                gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer())
                gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW)
                gl.enableVertexAttribArray(0)
                gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0)
                Object.assign($('screen'), {width: W, height: H})
                pictures.from = await textureOf(m.from, 'image/jpeg')
                pictures.to = await textureOf(m.to, 'image/jpeg')
                pictures.ramp = ramp()
                $('language').value = m.language
                set = m.kept?.set ?? {}
                seconds = m.kept?.seconds ?? 1
                makeCards()
                filter()
                pick(list.find(t => t.name === (m.kept?.name ?? 'CrossZoom')) ?? list[0])
                cards.get(picked)?.scrollIntoView({block: 'center'})
                requestAnimationFrame(frame)
                break
            }
            case 'code':
                if (m.n !== asked) break
                $('said').dataset.code = m.error ? '1' : ''
                $('said').textContent = m.error ?? ''
                if (!m.error) $('code').textContent = m.text
                vscode.postMessage({type: 'state', state: {name: picked.name, code: m.text, error: m.error, shown: $('count').textContent, drawn: [...cards.values()].filter(c => c.dataset.drawn).length}})
                break
            case 'texture':
                files.set(m.path, m.data ? await textureOf(m.data, 'image/png') : m.error)
                for (const el of document.querySelectorAll('.file')) /** @type {any} */ (el).show()
                break
            case 'error':
                $('said').textContent = m.message
                break
            // The tests in the editor (`e2e/suite.js`).
            case 'test': {
                if (m.name) pick(/** @type {Transition} */ (list.find(t => t.name === m.name)))
                for (const [k, v] of Object.entries(m.set ?? {})) put(k, v)
                if (m.search !== undefined) {
                    $('search').value = m.search
                    filter()
                }
                if (m.progress !== undefined) {
                    pause()
                    progress = m.progress
                    $('progress').value = String(progress)
                }
                if (m.set) fields()
                if (m.click) $(m.click).click()
                if (m.compile) {
                    const wrong = list.map(t => {
                        const p = program(t)
                        const w = typeof p === 'string' ? `${t.name}: ${p}` : ''
                        letGo(t)
                        return w
                    }).filter(Boolean)
                    vscode.postMessage({type: 'state', state: {wrong}})
                }
                changed()
            }
        }
    })
    vscode.postMessage({type: 'ready'})
})()
