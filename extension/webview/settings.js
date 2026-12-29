// @ts-check
'use strict'

/**
 * Project Settings' page (`project-settings.js`): `wc3.bni`'s settings,
 * each with what it does, and Test Map's state. It shows the text as the
 * extension sends it (`state`) and asks for changes (`set`, `browse` ...),
 * which come back as a new state: a field typed into keeps its value and
 * focus while the state catches up.
 */
;(() => {
    // @ts-ignore
    const vscode = acquireVsCodeApi()
    const page = /** @type {HTMLElement} */ (document.getElementById('page'))
    /** @type {any} */
    let state = null
    /** Empty rows added to a list, not yet typed into: by the list's id. */
    const extra = new Map()
    const send = (/** @type {any} */ m) => vscode.postMessage(m)

    /** @param {string} tag @param {Record<string, any>} [props] @param {...(Node|string|null|false)} kids */
    function h(tag, props = {}, ...kids) {
        const el = document.createElement(tag)
        for (const [k, v] of Object.entries(props)) {
            if (v === undefined || v === null || v === false) continue
            if (k === 'class') el.className = v
            else if (k.startsWith('on')) el.addEventListener(k.slice(2), v)
            else if (k === 'dataset') Object.assign(el.dataset, v)
            else if (k in el) /** @type {any} */ (el)[k] = v
            else el.setAttribute(k, v)
        }
        for (const kid of kids) if (kid) el.append(kid)
        return el
    }

    /** `code` spans and `**bold**` of a help's Markdown, the rest as text. */
    function md(/** @type {string} */ text) {
        const out = h('span')
        for (const part of text.split(/(`[^`]+`|\*\*[^*]+\*\*)/)) {
            if (part.startsWith('`') && part.endsWith('`') && part.length > 1) out.append(h('code', {}, part.slice(1, -1)))
            else if (part.startsWith('**')) out.append(h('b', {}, part.slice(2, -2)))
            else if (part) out.append(part)
        }
        return out
    }

    const icon = (/** @type {string} */ name) => h('i', {class: `fa-solid fa-${name}`})
    const button = (/** @type {string} */ label, /** @type {() => void} */ on, /** @type {string} */ [glyph, tip, cls] = []) =>
        h('button', {class: cls ?? '', onclick: on, title: tip ?? ''}, glyph ? icon(glyph) : null, label ? ` ${label}` : null)

    let timer = 0
    /** A key's values sent: every field of its list, as typed. */
    function sendKey(/** @type {string} */ id) {
        const [section, index, key] = id.split('|')
        const fields = /** @type {HTMLInputElement[]} */ ([...page.querySelectorAll(`[data-list="${CSS.escape(id)}"]`)])
        let values = fields.map(f => f.value)
        if (fields[0]?.dataset.pair) {
            // Two numbers of one value: sent when both are there, or neither.
            if (!values[0].trim() !== !values[1].trim()) return
            values = values[0].trim() ? [values.join(',')] : []
        }
        send({type: 'set', section, index: Number(index), key, values})
        if (fields.some(f => f.value.trim()) && extra.get(id)) extra.set(id, Math.max(0, extra.get(id) - fields.filter(f => f.dataset.extra && f.value.trim()).length))
    }
    const typed = (/** @type {string} */ id) => {
        clearTimeout(timer)
        timer = window.setTimeout(() => sendKey(id), 350)
    }

    /** One setting: its name, its field(s), what it does. */
    function setting(/** @type {any} */ section, /** @type {number} */ index, /** @type {any} */ k, /** @type {string[]} */ values) {
        const id = `${section.name}|${index}|${k.name}`
        const path = ['folder', 'folderOrMap', 'file'].includes(k.kind)
        const placeholder = k.default ? `left out: ${k.default}` : ''
        /** A field of one value. */
        const field = (/** @type {string} */ v, /** @type {number} */ slot, /** @type {boolean} */ isExtra = false) => {
            const fid = `${id}|${slot}`
            if (k.kind === 'flag' || k.kind === 'choice') {
                const options = k.kind === 'flag' ? [['1', '1 — on'], ['0', '0 — off']] : k.choices.map((/** @type {string} */ c) => [c, c])
                return h('select', {dataset: {id: fid, list: id}, onchange: () => sendKey(id)},
                    h('option', {value: ''}, k.default ? `left out (${k.default})` : 'left out'),
                    ...options.map(([val, label]) => h('option', {value: val, selected: v === val}, label)))
            }
            if (k.kind === 'pair') {
                const two = v.split(',')
                const shown = k.name === 'window_size' ? ['800', '600'] : ['10', '20']
                return h('span', {class: 'pair', title: placeholder}, ...shown.map((p, i) => h('input', {type: 'number', step: 1, value: (two[i] ?? '').trim(), placeholder: p, dataset: {id: `${fid}|${i}`, list: id, pair: '1'}, oninput: () => typed(id)})))
            }
            return h('input', {
                type: k.kind === 'number' ? 'number' : 'text', step: k.kind === 'number' ? 'any' : undefined, value: v, spellcheck: false,
                placeholder: k.kind === 'player' ? 'player2=computer,orc,hard' : k.kind === 'mask' ? 'src/**/*.j' : k.many ? '' : placeholder,
                dataset: {id: fid, list: id, ...(path ? {drop: k.kind} : {}), ...(isExtra ? {extra: '1'} : {})}, oninput: () => typed(id),
            })
        }
        const row = (/** @type {string} */ v, /** @type {number} */ slot, /** @type {boolean} */ isExtra = false) => h('div', {class: 'row'},
            field(v, slot, isExtra),
            path && button('', () => send({type: 'browse', section: section.name, index, key: k.name, slot}), ['folder-open', 'Browse…']),
            k.many && button('', () => {
                if (isExtra) extra.set(id, (extra.get(id) ?? 1) - 1)
                const rest = values.filter((_, i) => i !== slot)
                send({type: 'set', section: section.name, index, key: k.name, values: rest})
                if (isExtra) render()
            }, ['xmark', 'Remove', 'icon']))
        const rows = k.many
            ? [...values.map((v, i) => row(v, i)), ...Array.from({length: extra.get(id) ?? 0}, (_, i) => row('', values.length + i, true))]
            : [row(values[0] ?? '', 0)]
        const add = k.many && button(k.kind === 'player' ? 'Add Player' : 'Add', () => {
            if (path) send({type: 'browse', section: section.name, index, key: k.name, slot: -1})
            else {
                extra.set(id, (extra.get(id) ?? 0) + 1)
                render()
                const fields = page.querySelectorAll(`[data-list="${CSS.escape(id)}"]`)
                /** @type {HTMLElement} */ (fields[fields.length - 1])?.focus()
            }
        }, ['plus'])
        return h('div', {class: 'setting'},
            h('div', {class: 'name'}, h('code', {}, k.kind === 'player' ? 'playerN' : k.name)),
            h('div', {class: 'value'}, ...rows, add,
                h('div', {class: 'help'}, md(k.help), (k.many || k.kind === 'pair') && k.default ? h('div', {class: 'default'}, `Left out: ${k.default}.`) : null)))
    }

    /** Test Map's state by each `[test]`, with what to do about it. */
    const testCards = () => state.tests?.length ? state.tests.map((/** @type {any} */ t) => testCard(t, state.tests.length > 1)) : [testCard(null, false)]
    function testCard(/** @type {any} */ t, /** @type {boolean} */ named) {
        if (!t) return h('section', {class: 'card'}, h('p', {class: 'muted'}, state.said || 'Asking…'))
        const ok = !!t.launch
        const what = t.runner === 'wc3-run' ? 'wc3-run (the original Game.dll, no Wine)' : t.runner === 'reforged' ? 'Reforged itself' : t.runner === 'command' ? 'the project\'s command' : 'the game itself'
        return h('section', {class: 'card test'},
            h('h2', {}, icon('play test-map'), ` Test Map${named ? `: ${t.name || 'the default'}` : ''}`),
            h('div', {class: 'facts'},
                h('div', {}, h('span', {class: 'label'}, 'Game'), t.game ? h('code', {}, t.game) : h('span', {class: 'bad'}, 'not chosen')),
                t.version && h('div', {}, h('span', {class: 'label'}, 'Version'), h('code', {}, t.version)),
                ok && h('div', {}, h('span', {class: 'label'}, 'Runs with'), what)),
            ok ? h('p', {class: 'good'}, icon('circle-check'), ' Ready.') : h('p', {class: 'bad'}, icon('circle-xmark'), ` ${t.error}`),
            t.note && h('p', {class: 'muted'}, icon('circle-info'), ` ${t.note}`),
            h('div', {class: 'buttons'},
                button(t.game ? 'Choose Another Folder…' : 'Choose the Game Folder…', () => send({type: 'chooseGame', name: t.name}), ['folder-open']),
                ok && button('Test Map', () => send({type: 'test', name: t.name}), ['play test-map'])),
            state.said && h('p', {class: 'muted'}, state.said))
    }

    function render() {
        if (!state) return
        // The field being typed into: kept as it is.
        const active = /** @type {HTMLInputElement|null} */ (document.activeElement)
        const keep = active?.dataset?.id ? {id: active.dataset.id, value: active.value, start: active.selectionStart, end: active.selectionEnd} : null
        const cards = []
        /** Said of a section wc3.local.bni has: shown and changed there. */
        const mine = (/** @type {any} */ s) => state.local?.includes(s.name) ? button('wc3.local.bni', () => send({type: 'openText', local: true}), ['user', 'Your own, from wc3.local.bni: it replaces this section of wc3.bni, and changes here go there']) : null
        for (const s of state.sections) {
            const v = state.values.find((/** @type {any} */ x) => x.name === s.name)
            const places = v?.places ?? []
            if (s.many) {
                places.forEach((/** @type {any} */ values, /** @type {number} */ i) => cards.push(h('section', {class: 'card'},
                    h('h2', {}, `${s.title}: ${values.name?.[0] || 'the default'}`, h('span', {class: 'section'}, ` [${s.name}]`), mine(s),
                        state.written?.[s.name] > 0 && button('', () => send({type: 'removePart', section: s.name, index: i}), ['trash', `Remove this [${s.name}]`, 'icon right'])),
                    i === 0 ? h('p', {class: 'help'}, md(s.help)) : null,
                    ...s.keys.map((/** @type {any} */ k) => setting(s, i, k, values[k.name] ?? [])))))
                cards.push(h('div', {class: 'add-section'}, button(s.name === 'build' ? 'Add Build' : 'Add Test', () => send({type: 'addPart', section: s.name}), ['plus'])))
            } else {
                const values = places[0] ?? {}
                cards.push(h('section', {class: 'card'},
                    h('h2', {}, s.title, h('span', {class: 'section'}, ` [${s.name}]`), mine(s)),
                    h('p', {class: 'help'}, md(s.help)),
                    ...s.keys.map((/** @type {any} */ k) => setting(s, 0, k, values[k.name] ?? []))))
            }
            if (s.name === 'project') cards.push(...testCards())
        }
        page.replaceChildren(
            h('header', {},
                h('h1', {}, 'Project Settings'),
                h('code', {class: 'muted'}, state.root),
                button('Open wc3.bni', () => send({type: 'openText'}), ['file-lines', 'The same settings as text'])),
            ...cards,
            h('p', {class: 'muted footer'}, 'The languages\' settings ([jass], [vjass] ...), [lint] and [external] are edited in the text; hover a key there for its help.'))
        if (keep) {
            const el = /** @type {HTMLInputElement|null} */ (page.querySelector(`[data-id="${CSS.escape(keep.id)}"]`))
            if (el) {
                if ('selectionStart' in el && el.tagName === 'INPUT') {
                    el.value = keep.value
                    try {
                        el.setSelectionRange(keep.start, keep.end)
                    } catch {}
                }
                el.focus()
            }
        }
    }

    window.addEventListener('message', e => {
        if (e.data?.type !== 'state') return
        state = e.data
        render()
    })
    send({type: 'ready'})
})()
