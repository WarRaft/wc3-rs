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
    Object.assign(window, {onlySwitch})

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
