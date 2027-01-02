// @ts-check
'use strict'

/**
 * What every page of the extension shares (`webview-kit.js` puts it in):
 *
 * - **Tooltips.** VS Code's webviews show no `title`, so an element's is
 *   the page's own tooltip: `data-tip` its name, `data-key` its key,
 *   `data-more` what it does (a `title` is taken as `data-tip`, its
 *   lines after the first as `data-more`, now and whenever one is set).
 * - **Keys.** `data-hotkey` is a key (`E`, `Ctrl+Z`, `Shift+F2`; Ctrl is
 *   Cmd on a Mac) that clicks the element while it's shown, and it's in
 *   its tooltip; not while typing in a field.
 * - **`onlySwitch`**: a list's filter to what's the map's own (or changed),
 *   the same wherever a list mixes it with the game's.
 * - **`groupChoice`**, **`rowsByScroll`**: a long list's groups to choose
 *   from, its rows made as it's scrolled to them.
 * - **Angles.** `angleInput(input, unit, kind)`, or `data-angle="deg turn"`
 *   on an input: the same angle under it in the other unit, and a dial to
 *   set it by the mouse; each follows the others, however one is changed.
 *   The input is the page's still: it has the value the file takes, and
 *   the page hears `input` (and `change` at the end), whatever was edited.
 * - **Files dropped.** `data-drop="texture"` on an input (`model`,
 *   `sound`, `any`; `file`, `folder`, `folderOrMap`; with ` list`: added
 *   to a list): a file dropped there from VS Code's Explorer becomes its
 *   text (`file-drop.js` checks it), heard by the page as if typed.
 * - **`esc`**: text in HTML (the extension's side: `webview-kit.js`).
 */
;(() => {
    Object.assign(window, {esc: (/** @type {unknown} */ s) => String(s).replace(/[&<>"]/g, c => (/** @type {Record<string, string>} */ ({'&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;'}))[c])})
    const mac = /Mac/.test(navigator.platform)
    const tip = document.createElement('div')
    tip.className = 'kit-tip'
    tip.hidden = true
    const ready = () => document.body.append(tip)
    if (document.body) ready()
    else document.addEventListener('DOMContentLoaded', ready)

    /** A key as it's shown here: Ctrl as ⌘ on a Mac. */
    const shown = (/** @type {string} */ key) => mac ? key.replace(/\bCtrl\+/g, '⌘').replace(/\bAlt\+/g, '⌥').replace(/\bShift\+/g, '⇧') : key

    /** A `title` made the page's tooltip. */
    const adopt = (/** @type {Element} */ el) => {
        const title = el.getAttribute('title')
        if (title === null) return
        el.removeAttribute('title')
        if (!title) return
        const [head, ...more] = title.split(/\n/)
        const h = /** @type {HTMLElement} */ (el)
        if (!h.dataset.tip) h.dataset.tip = head
        if (more.length && !h.dataset.more) h.dataset.more = more.join('\n')
    }
    const adoptAll = (/** @type {ParentNode} */ root) => root.querySelectorAll('[title]').forEach(adopt)
    adoptAll(document)
    new MutationObserver(records => {
        for (const r of records) {
            if (r.type === 'attributes') adopt(/** @type {Element} */ (r.target))
            else r.addedNodes.forEach(n => {
                if (n instanceof Element) {
                    adopt(n)
                    adoptAll(n)
                }
            })
        }
    }).observe(document.documentElement, {subtree: true, childList: true, attributes: true, attributeFilter: ['title']})

    function show(/** @type {HTMLElement} */ el) {
        const head = document.createElement('div')
        head.className = 'kit-tip-head'
        head.append(el.dataset.tip ?? '')
        const key = el.dataset.hotkey ?? el.dataset.key
        if (key) head.append(Object.assign(document.createElement('kbd'), {textContent: shown(key)}))
        tip.replaceChildren(head)
        if (el.dataset.more) tip.append(Object.assign(document.createElement('div'), {className: 'kit-tip-more', textContent: el.dataset.more}))
        tip.hidden = false
        const r = el.getBoundingClientRect()
        const t = tip.getBoundingClientRect()
        const left = Math.max(4, Math.min(window.innerWidth - t.width - 4, r.left + r.width / 2 - t.width / 2))
        const below = r.bottom + 6
        const top = below + t.height > window.innerHeight - 4 ? r.top - t.height - 6 : below
        tip.style.left = `${left}px`
        tip.style.top = `${Math.max(4, top)}px`
    }
    let over = /** @type {HTMLElement | null} */ (null)
    let timer = 0
    document.addEventListener('mouseover', e => {
        const el = /** @type {HTMLElement | null} */ (/** @type {HTMLElement} */ (e.target).closest?.('[data-tip]'))
        if (el === over) return
        over = el
        clearTimeout(timer)
        tip.hidden = true
        if (el) timer = window.setTimeout(() => over === el && el.isConnected && show(el), 350)
    })
    const hide = () => {
        clearTimeout(timer)
        over = null
        tip.hidden = true
    }
    document.addEventListener('mousedown', hide)
    document.addEventListener('mouseleave', hide)
    window.addEventListener('blur', hide)
    document.addEventListener('scroll', hide, true)

    /**
     * A switch showing only some of a list: `label` (`Custom only`), how many
     * there are after it. `show(on, count)`: as it is now; none and off, it
     * can't be turned on.
     * @param {string} label @param {string} more @param {(on: boolean) => void} onchange
     */
    const onlySwitch = (label, more, onchange) => {
        const input = Object.assign(document.createElement('input'), {type: 'checkbox'})
        const text = document.createElement('span')
        const el = document.createElement('label')
        el.className = 'kit-only'
        el.dataset.tip = label
        el.dataset.more = more
        el.append(input, text)
        input.addEventListener('change', () => onchange(input.checked))
        return Object.assign(el, {
            show(/** @type {boolean} */ on, /** @type {number} */ count) {
                input.checked = on
                input.disabled = !on && !count
                el.classList.toggle('none', input.disabled)
                text.textContent = `${label} (${count})`
            },
        })
    }
    /**
     * A `select` of a list's groups, one's rows alone shown: `show(groups,
     * picked)`, `groups` each one's count by its name (`Units · Human`: under
     * a heading `Units`). Empty: all of them. One picked that's not among
     * them stays, with 0.
     * @param {(group: string) => void} onchange
     */
    const groupChoice = onchange => {
        const select = document.createElement('select')
        select.className = 'kit-groups'
        select.onchange = () => onchange(select.value)
        return Object.assign(select, {
            show(/** @type {Map<string, number>} */ groups, /** @type {string} */ picked) {
                const all = picked && !groups.has(picked) ? new Map([...groups, [picked, 0]]) : groups
                const option = (/** @type {string} */ value, /** @type {string} */ text, /** @type {number} */ n) => Object.assign(document.createElement('option'), {value, textContent: `${text} (${n})`})
                const rows = [option('', 'All', [...groups.values()].reduce((a, b) => a + b, 0))]
                /** @type {Map<string, HTMLOptGroupElement>} */
                const heads = new Map()
                for (const [name, n] of all) {
                    const at = name.indexOf(' · ')
                    if (at < 0) {
                        rows.push(option(name, name, n))
                        continue
                    }
                    const head = name.slice(0, at)
                    let box = heads.get(head)
                    if (!box) {
                        box = Object.assign(document.createElement('optgroup'), {label: head})
                        heads.set(head, box)
                        rows.push(/** @type {any} */ (box))
                    }
                    box.append(option(name, name.slice(at + 3), n))
                }
                select.replaceChildren(...rows)
                select.value = picked
            },
        })
    }

    /**
     * `list` filled with `items`' rows (`row` makes one), all of them: the
     * first `CHUNK` now (`least` of them at least), the rest as it's scrolled
     * to its end. Filled again: the last filling's way ends. `made` of what it
     * returns: how many rows there are so far (`least` next time, for the
     * list to stay where it's scrolled).
     * @template T
     * @param {HTMLElement} list @param {T[]} items @param {(item: T) => Node} row
     */
    const CHUNK = 300
    /** @type {WeakMap<HTMLElement, IntersectionObserver>} */
    const filling = new WeakMap()
    const rowsByScroll = (/** @type {HTMLElement} */ list, /** @type {any[]} */ items, /** @type {(item: any) => Node} */ row, least = 0) => {
        filling.get(list)?.disconnect()
        const state = {made: 0}
        const end = document.createElement('div')
        end.className = 'kit-more'
        const more = (/** @type {number} */ to) => {
            const rows = items.slice(state.made, to).map(row)
            state.made += rows.length
            end.before(...rows)
            if (state.made >= items.length) {
                seen.disconnect()
                end.remove()
            }
        }
        const seen = new IntersectionObserver(met => {
            if (!met.some(m => m.isIntersecting)) return
            more(state.made + CHUNK)
            // (Still in view: said again only when it's watched anew.)
            seen.unobserve(end)
            if (end.isConnected) seen.observe(end)
        }, {root: list, rootMargin: '400px'})
        filling.set(list, seen)
        const at = list.scrollTop
        list.replaceChildren(end)
        seen.observe(end)
        more(Math.max(CHUNK, least))
        list.scrollTop = at
        return state
    }
    Object.assign(window, {onlySwitch, groupChoice, rowsByScroll})

    const el = (/** @type {string} */ tag, /** @type {string} */ className, /** @type {Node[]} */ ...inside) => {
        const e = document.createElement(tag)
        e.className = className
        e.append(...inside)
        return e
    }
    const FULL = 2 * Math.PI
    /**
     * The dial: a circle, a needle from its middle. `point(a)` turns the
     * needle to `a` (radians, 0 to the right, up from there; null: none),
     * `at(e)` is where the mouse is round it.
     */
    function angleDial() {
        const needle = el('i', '')
        const dial = el('span', 'kit-dial', needle)
        dial.dataset.tip = 'Drag to turn (with Shift: by 15°)'
        // (In a label: not its field's click.)
        dial.onclick = e => e.preventDefault()
        return Object.assign(dial, {
            point: (/** @type {number | null} */ a) => {
                needle.hidden = a === null || !Number.isFinite(a)
                needle.style.transform = `rotate(${-(a ?? 0)}rad)`
            },
            at: (/** @type {MouseEvent} */ e) => {
                const r = dial.getBoundingClientRect()
                return Math.atan2(r.top + r.height / 2 - e.clientY, e.clientX - r.left - r.width / 2)
            },
        })
    }

    /**
     * An angle's `input` with the other unit's under it, linked.
     * @param {HTMLInputElement} input
     * @param {'deg' | 'rad'} unit  what the input is in
     * @param {boolean} [any]  below 0 it's no angle (any): the other's empty
     */
    function angleOther(input, unit, any) {
        const other = Object.assign(document.createElement('input'), {type: 'number', step: unit === 'deg' ? '0.01' : '1'})
        const digits = unit === 'deg' ? 1e4 : 100
        const write = (/** @type {number} */ v, /** @type {number} */ d) => String(Math.round(v * d) / d)
        const follow = () => {
            if (document.activeElement === other) return
            const v = input.value.trim() === '' ? NaN : Number(input.value)
            other.value = Number.isFinite(v) && !(any && v < 0) ? write(unit === 'deg' ? v * Math.PI / 180 : v * 180 / Math.PI, digits) : ''
        }
        other.oninput = e => {
            e.stopPropagation()
            const v = Number(other.value)
            if (other.value === '' || !Number.isFinite(v)) return
            input.value = unit === 'deg' ? write(v * 180 / Math.PI, 100) : write(v * Math.PI / 180, 1e5)
            input.dispatchEvent(new Event('input', {bubbles: true}))
        }
        other.onchange = e => {
            e.stopPropagation()
            input.dispatchEvent(new Event('change', {bubbles: true}))
        }
        other.onkeydown = e => {
            if (e.key === 'Enter') input.dispatchEvent(new KeyboardEvent('keydown', {key: 'Enter'}))
        }
        other.onblur = () => {
            input.dispatchEvent(new FocusEvent('blur'))
            follow()
        }
        /** @type {(() => void)[]} */
        const heard = [follow]
        const tell = () => heard.forEach(f => f())
        input.addEventListener('input', tell)
        // What the page writes in it, and whether it's off, too.
        for (const key of /** @type {const} */ (['value', 'disabled'])) {
            const own = /** @type {PropertyDescriptor} */ (Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, key))
            Object.defineProperty(input, key, {
                configurable: true,
                get() { return own.get?.call(this) },
                set(v) {
                    own.set?.call(this, v)
                    if (key === 'disabled') other.disabled = !!v
                    tell()
                },
            })
        }
        other.disabled = input.disabled
        follow()
        return {other, heard}
    }

    /**
     * An angle's whole control round `input` (put where it was): the
     * input, the other unit under it, the dial.
     * @param {HTMLInputElement} input
     * @param {'deg' | 'rad'} unit  what the input is in
     * @param {'turn' | 'half' | 'free' | 'lean'} kind  what the dial gives:
     *   0 to 360° (below 0: any, no needle), 0 to 180°, any number of turns
     *   on from what it is, or a `maxPitch` or `maxRoll`: below 0 a turn of
     *   its own, above 0 the most it leans with the ground
     */
    function angleInput(input, unit, kind) {
        const dial = angleDial()
        const mark = (/** @type {string} */ u) => el('span', 'kit-angle-unit', document.createTextNode(u === 'deg' ? '°' : 'rad'))
        const box = el('span', 'kit-angle')
        input.replaceWith(box)
        const {other, heard} = angleOther(input, unit, kind === 'turn')
        box.append(el('span', 'kit-angle-fields',
            el('span', 'kit-angle-field', input, mark(unit)),
            el('span', 'kit-angle-field', other, mark(unit === 'deg' ? 'rad' : 'deg'))), dial)
        const per = unit === 'deg' ? 180 / Math.PI : 1
        const now = () => input.value.trim() === '' ? NaN : Number(input.value) / per
        const put = (/** @type {number} */ a) => {
            const d = unit === 'deg' ? 100 : 1e5
            input.value = String(Math.round(a * per * d) / d || 0)
            input.dispatchEvent(new Event('input', {bubbles: true}))
        }
        const change = () => input.dispatchEvent(new Event('change', {bubbles: true}))
        // A lean at 0 is neither: what the dial makes it, a turn unless said.
        let leans = false
        /** @type {HTMLButtonElement[]} */
        let ways = []
        if (kind === 'lean') {
            ways = [['Turned', 'A turn of its own (a value below 0), whatever the ground'], ['With the ground', 'It leans as the ground does, at most so far (a value above 0)']].map(([text, more], i) => {
                const b = /** @type {HTMLButtonElement} */ (el('button', '', document.createTextNode(text)))
                b.type = 'button'
                Object.assign(b.dataset, {tip: text, more})
                b.onclick = e => {
                    e.preventDefault()
                    leans = !!i
                    const a = now()
                    if (a && a > 0 !== leans) {
                        put(-a)
                        change()
                    } else show()
                }
                return b
            })
            box.append(el('span', 'kit-angle-ways', ...ways))
        }
        const show = () => {
            const a = now()
            if (a) leans = a > 0
            dial.point(Number.isNaN(a) || (kind === 'turn' && a < 0) ? null : kind === 'lean' ? Math.abs(a) : a)
            dial.classList.toggle('off', input.disabled)
            ways.forEach((b, i) => {
                b.classList.toggle('on', leans === !!i)
                b.disabled = input.disabled
            })
        }
        const turnTo = (/** @type {MouseEvent} */ e) => {
            let a = dial.at(e)
            const step = Math.PI / (e.shiftKey ? 12 : 180)
            a = Math.round(a / step) * step
            const round = ((a % FULL) + FULL) % FULL
            const half = a >= 0 ? a : a < -Math.PI / 2 ? Math.PI : 0
            const was = now() || 0
            if (kind === 'turn') a = round
            else if (kind === 'half') a = half
            else if (kind === 'lean') a = leans ? half : -round
            else a = was + ((((a - was) % FULL) + FULL + Math.PI) % FULL) - Math.PI
            put(a)
        }
        dial.onpointerdown = e => {
            if (e.button !== 0 || input.disabled) return
            e.preventDefault()
            box.classList.add('turning')
            turnTo(e)
            const end = () => {
                window.removeEventListener('pointermove', turnTo)
                window.removeEventListener('pointerup', end)
                window.removeEventListener('pointercancel', end)
                box.classList.remove('turning')
                change()
            }
            window.addEventListener('pointermove', turnTo)
            window.addEventListener('pointerup', end)
            window.addEventListener('pointercancel', end)
        }
        heard.push(show)
        show()
        return box
    }
    Object.assign(window, {angleDial, angleOther, angleInput})
    const adoptAngles = (/** @type {Document | Element} */ root) => [root, ...root.querySelectorAll('input[data-angle]')].forEach(i => {
        if (!(i instanceof HTMLInputElement && i.dataset.angle)) return
        const [unit, kind] = i.dataset.angle.split(' ')
        i.removeAttribute('data-angle')
        angleInput(i, /** @type {'deg'} */ (unit), /** @type {'turn'} */ (kind))
    })
    adoptAngles(document)
    new MutationObserver(records => {
        for (const r of records) for (const n of r.addedNodes) if (n instanceof Element) adoptAngles(n)
    }).observe(document, {childList: true, subtree: true})

    // The page's `vscode`, which can be asked for once: kept for the kit too.
    /** @type {any} */
    let api
    const acquire = /** @type {any} */ (window).acquireVsCodeApi
    if (acquire) Object.assign(window, {acquireVsCodeApi: () => (api ??= acquire())})

    // A file from VS Code's Explorer over the page, and dropped on a field.
    const URIS = 'application/vnd.code.uri-list'
    const TAKES = /** @type {Record<string, string>} */ ({texture: 'texture', model: 'model', sound: 'sound', any: 'file', file: 'file', folder: 'folder', folderOrMap: 'folder or map'})
    const fieldAt = (/** @type {Event} */ e) => {
        const at = /** @type {Element | null} */ (e.target instanceof Element ? e.target : null)
        const own = at?.closest('input, textarea')
        // (What's beside the input is its too: an icon's picture, a label.)
        return /** @type {HTMLInputElement | null} */ (own ?? at?.closest('label, .obj-value-box')?.querySelector('input[data-drop]') ?? null)
    }
    /** @type {HTMLInputElement | null} */
    let under = null
    let away = 0
    const mark = (/** @type {HTMLInputElement | null} */ field) => {
        if (under !== field) {
            under?.classList.remove('kit-drop')
            under = field
            if (field?.dataset.drop && !field.disabled) field.classList.add('kit-drop')
        }
        // (No event says the drag left the page for good: they stop coming.)
        clearTimeout(away)
        if (field) away = window.setTimeout(() => mark(null), 400)
    }
    document.addEventListener('dragover', e => {
        if (!e.dataTransfer?.types.includes(URIS)) return
        const field = fieldAt(e)
        mark(field)
        if (!field) return
        e.preventDefault()
        e.stopPropagation()
        e.dataTransfer.dropEffect = 'copy'
    }, true)
    let asked = 0
    /** @type {Map<number, {field: HTMLInputElement, list: boolean}>} */
    const waiting = new Map()
    document.addEventListener('drop', e => {
        if (!e.dataTransfer?.types.includes(URIS)) return
        const field = fieldAt(e)
        mark(null)
        if (!field) return
        e.preventDefault()
        e.stopPropagation()
        const [kind, list] = field.disabled ? [] : (field.dataset.drop ?? '').split(' ')
        const uris = e.dataTransfer.getData(URIS).split(/\r?\n/).filter(u => u && !u.startsWith('#'))
        waiting.set(++asked, {field, list: list === 'list'})
        api?.postMessage({type: 'fileDrop', id: asked, uris, kind: kind ?? ''})
    }, true)
    window.addEventListener('message', e => {
        if (e.data?.type !== 'fileDropped') return
        e.stopImmediatePropagation()
        const w = waiting.get(e.data.id)
        waiting.delete(e.data.id)
        if (!w || e.data.error) return
        const {field, list} = w
        field.value = list && field.value.trim() ? `${field.value.trim()},${e.data.value}` : e.data.value
        field.dispatchEvent(new Event('focusin', {bubbles: true}))
        field.dispatchEvent(new Event('input', {bubbles: true}))
        field.dispatchEvent(new Event('change', {bubbles: true}))
    })
    // What a field that takes a file says of it.
    const adoptDrops = (/** @type {Document | Element} */ root) => [root, ...root.querySelectorAll('input[data-drop]')].forEach(i => {
        if (!(i instanceof HTMLInputElement && i.dataset.drop)) return
        adopt(i)
        const [kind, list] = i.dataset.drop.split(' ')
        const how = `Drop a ${TAKES[kind]} here from the Explorer, holding Shift${list ? ': added to the list' : ''}`
        if (!i.dataset.tip) i.dataset.tip = how
        else if (!i.dataset.more?.includes(how)) i.dataset.more = [i.dataset.more, how].filter(Boolean).join('\n')
    })
    adoptDrops(document)
    new MutationObserver(records => {
        for (const r of records) for (const n of r.addedNodes) if (n instanceof Element) adoptDrops(n)
    }).observe(document, {childList: true, subtree: true})

    /** The key of a key press, as `data-hotkey` writes it. */
    const keyOf = (/** @type {KeyboardEvent} */ e) => {
        const k = e.key === ' ' ? 'Space' : e.key.length === 1 ? e.key.toUpperCase() : e.key
        return [(mac ? e.metaKey : e.ctrlKey) && 'Ctrl', e.altKey && 'Alt', e.shiftKey && (k.length > 1 || /^[A-Z]$/.test(k)) && 'Shift', k].filter(Boolean).join('+')
    }
    document.addEventListener('keydown', e => {
        const t = /** @type {HTMLElement} */ (e.target)
        if (t instanceof HTMLInputElement && t.type !== 'checkbox' && t.type !== 'range' || t instanceof HTMLTextAreaElement || t instanceof HTMLSelectElement || t.isContentEditable) return
        const key = keyOf(e)
        for (const el of /** @type {NodeListOf<HTMLElement>} */ (document.querySelectorAll('[data-hotkey]'))) {
            if (el.dataset.hotkey?.toUpperCase() !== key.toUpperCase()) continue
            if (/** @type {HTMLButtonElement} */ (el).disabled || !el.offsetParent) continue
            e.preventDefault()
            e.stopImmediatePropagation()
            el.click()
            hide()
            return
        }
    }, true)
})()
