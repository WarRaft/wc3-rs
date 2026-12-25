'use strict'

/**
 * The editor's keys: what each action's are, the person's own over them
 * (VS Code's setting `wc3.editor.keys`: one for all maps), the window's
 * list where they're changed. The actions themselves are `editor.js`'s.
 *
 * A key is written `Ctrl+Alt+Shift+K`, `K` where it is on the keyboard
 * (its US letter, whatever the layout); Ctrl is Cmd on a Mac.
 */
const EditorKeys = (() => {
    const mac = /Mac/.test(navigator.platform)
    /** Keys named by what they do (a numpad's without Num Lock too). */
    const NAMED = ['ArrowUp', 'ArrowDown', 'ArrowLeft', 'ArrowRight', 'PageUp', 'PageDown', 'Home', 'End', 'Insert', 'Delete', 'Backspace', 'Enter', 'Tab', 'Space']
    const SIGNS = {Equal: '=', Minus: '-', BracketLeft: '[', BracketRight: ']', Backslash: '\\', Semicolon: ';', Quote: "'", Comma: ',', Period: '.', Slash: '/', Backquote: '`', IntlBackslash: '<'}
    const NUMPAD = {Add: 'Num +', Subtract: 'Num -', Multiply: 'Num *', Divide: 'Num /', Decimal: 'Num .', Enter: 'Num Enter'}
    const SHOWN = {ArrowUp: '↑', ArrowDown: '↓', ArrowLeft: '←', ArrowRight: '→', PageUp: 'Page Up', PageDown: 'Page Down'}

    /** The key of a press without what's held with it; null: one of those (Ctrl ...), or Esc (not anyone's). */
    function baseOf(e) {
        if (e.code === 'Escape' || ['Control', 'Shift', 'Alt', 'Meta', 'CapsLock', 'Dead'].includes(e.key) && !e.code) return null
        if (/^(Control|Shift|Alt|Meta|OS|CapsLock|NumLock|Fn)/.test(e.code)) return null
        const pad = /^Numpad(.+)$/.exec(e.code)
        if (pad && pad[1] !== 'Enter') return NAMED.includes(e.key) ? e.key : NUMPAD[pad[1]] ?? `Num ${pad[1]}`
        if (pad) return 'Num Enter'
        const plain = /^(?:Key|Digit)(.)$/.exec(e.code)
        return plain ? plain[1] : SIGNS[e.code] ?? (NAMED.includes(e.code) || /^F\d+$/.test(e.code) ? e.code : null)
    }
    /** A press as it's written; null: no key of anyone's. */
    function comboOf(e) {
        const base = baseOf(e)
        return base && `${e.ctrlKey || e.metaKey ? 'Ctrl+' : ''}${e.altKey ? 'Alt+' : ''}${e.shiftKey ? 'Shift+' : ''}${base}`
    }
    const KNOWN = new Set([...NAMED, ...Object.values(SIGNS), ...Object.values(NUMPAD), ...Array.from({length: 10}, (_, i) => `Num ${i}`), ...Array.from({length: 24}, (_, i) => `F${i + 1}`), ...'ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789'])
    /** A key as someone wrote it in the settings, as it's written here; null: not one. */
    function read(text) {
        let rest = String(text).trim()
        const held = new Set()
        for (let m; (m = /^(ctrl|cmd|alt|shift)\s*\+\s*(?=.)/i.exec(rest));) {
            held.add(m[1].toLowerCase().replace('cmd', 'ctrl'))
            rest = rest.slice(m[0].length)
        }
        const base = [...KNOWN].find(k => k.toLowerCase() === rest.toLowerCase())
        return base ? `${held.has('ctrl') ? 'Ctrl+' : ''}${held.has('alt') ? 'Alt+' : ''}${held.has('shift') ? 'Shift+' : ''}${base}` : null
    }
    /** A key as it's shown. */
    function shown(combo) {
        const m = /^(Ctrl\+)?(Alt\+)?(Shift\+)?(.+)$/.exec(combo)
        const base = SHOWN[m[4]] ?? m[4]
        return mac ? `${m[1] ? '⌘' : ''}${m[2] ? '⌥' : ''}${m[3] ? '⇧' : ''}${base}` : `${m[1] ?? ''}${m[2] ?? ''}${m[3] ?? ''}${base}`
    }

    class Keys {
        /** @param actions `{id, part, label, keys, ...}` each, `keys` its own; `custom` the setting: keys by id */
        constructor(actions, custom) {
            this.actions = actions
            this.set(custom)
        }

        /** The setting as it is now (what isn't an action's or a key: passed over). */
        set(custom) {
            this.custom = new Map()
            for (const a of this.actions) {
                const own = custom?.[a.id]
                if (Array.isArray(own)) this.custom.set(a.id, [...new Set(own.map(read).filter(Boolean))])
            }
        }

        /** An action's keys. */
        of(id) {
            return this.custom.get(id) ?? this.actions.find(a => a.id === id)?.keys ?? []
        }

        /** An action's keys as they're shown; '' without one. */
        shown(id) {
            return this.of(id).map(shown).join(', ')
        }

        /** The action of a key: the one it was given to before the one it's by itself; `but` one. */
        action(combo, but = null) {
            const has = this.actions.filter(a => a.id !== but && this.of(a.id).includes(combo))
            return has.find(a => this.custom.has(a.id)) ?? has[0] ?? null
        }

        /** The setting: only what isn't as it is by itself. */
        toSetting() {
            return Object.fromEntries(this.custom)
        }

        /** An action's keys changed; as they are by themselves: not in the setting. */
        give(id, combos) {
            const own = this.actions.find(a => a.id === id).keys
            if (combos.join('\n') === own.join('\n')) this.custom.delete(id)
            else this.custom.set(id, combos)
        }
    }

    const el = (tag, props = {}, ...children) => {
        const e = Object.assign(document.createElement(tag), props)
        e.append(...children)
        return e
    }
    const button = (icon, tip, onclick, className = 'key-op') => {
        const b = el('button', {className, onclick, innerHTML: `<i class="fa-solid fa-${icon}"></i>`})
        b.dataset.tip = tip
        b.setAttribute('aria-label', tip)
        return b
    }

    /** The list of the actions, each with its keys to change. */
    class List {
        /** @param root its element; `changed` after each change */
        constructor(root, keys, changed) {
            this.root = root
            this.keys = keys
            this.changed = changed
            /** The key waited for: `{id, at}` (`at` which of its keys, none: one more). */
            this.waits = null
            /** A key pressed that's another's: `{id, at, combo, of}`. */
            this.taken = null
            this.sure = false
            this.words = ''
            // Before anything else of the page (and VS Code) has it.
            window.addEventListener('keydown', e => {
                if (!this.waits) return
                e.preventDefault()
                e.stopImmediatePropagation()
                if (e.code === 'Escape') return this.wait(null)
                const combo = comboOf(e)
                if (combo) this.pressed(combo)
            }, true)
            this.search = el('input', {type: 'search', placeholder: 'Search: an action or a key', className: 'key-search'})
            this.search.oninput = () => {
                this.words = this.search.value
                this.render()
            }
            this.all = el('button', {className: 'key-all', onclick: () => {
                if (this.sure) {
                    this.keys.custom.clear()
                    this.sure = false
                    this.changed()
                } else this.sure = true
                this.render()
            }})
            this.rows = el('div', {className: 'key-rows'})
            root.append(el('div', {className: 'key-head'}, this.search, this.all), this.rows)
        }

        wait(waits) {
            this.waits = waits
            this.taken = null
            this.render()
        }

        pressed(combo) {
            const {id, at} = this.waits
            const other = this.keys.action(combo, id)
            this.waits = null
            if (other) this.taken = {id, at, combo, of: other}
            else this.put(id, at, combo)
            this.render()
        }

        /** Key `combo` given to an action, in place of its `at`th or as one more. */
        put(id, at, combo) {
            const now = [...this.keys.of(id)]
            if (at === undefined) now.push(combo)
            else now[at] = combo
            this.keys.give(id, [...new Set(now)])
            this.changed()
        }

        render() {
            const {keys} = this
            this.all.textContent = this.sure ? 'Click again: all as they were' : `All to defaults (${keys.custom.size} changed)`
            this.all.disabled = !keys.custom.size
            const words = this.words.toLowerCase().split(/\s+/).filter(Boolean)
            const rows = []
            let part = null
            for (const a of keys.actions) {
                const combos = keys.of(a.id)
                const text = `${a.part} ${a.label} ${combos.join(' ')} ${combos.map(shown).join(' ')}`.toLowerCase()
                if (!words.every(w => text.includes(w))) continue
                if (a.part !== part) rows.push(el('div', {className: 'key-part', textContent: part = a.part}))
                const waits = at => this.waits?.id === a.id && this.waits.at === at
                const row = el('div', {className: 'key-row'}, el('span', {className: 'key-name', textContent: a.label}))
                row.dataset.action = a.id
                combos.forEach((c, i) => {
                    const cap = el('button', {className: `key-cap${waits(i) ? ' waits' : ''}`, textContent: waits(i) ? 'Press a key… (Esc: leave it)' : shown(c), onclick: () => this.wait({id: a.id, at: i})})
                    cap.dataset.tip = 'Change: click, then press the key'
                    const other = keys.action(c, a.id)
                    if (other) {
                        cap.classList.add('twice')
                        cap.dataset.more = `${other.label} has it too: only one of them gets it`
                    }
                    row.append(el('span', {className: 'key-one'}, cap, button('xmark', `Take ${shown(c)} away`, () => {
                        keys.give(a.id, keys.of(a.id).filter(k => k !== c))
                        this.changed()
                        this.wait(null)
                    })))
                })
                if (waits(undefined)) row.append(el('button', {className: 'key-cap waits', textContent: 'Press a key… (Esc: leave it)', onclick: () => this.wait(null)}))
                else row.append(button('plus', combos.length ? 'One more key' : 'Give it a key', () => this.wait({id: a.id}), 'key-op key-add'))
                if (keys.custom.has(a.id)) {
                    row.append(button('rotate-left', `As it was: ${a.keys.map(shown).join(', ') || 'no key'}`, () => {
                        // (What another was given since stays its.)
                        keys.custom.delete(a.id)
                        this.changed()
                        this.wait(null)
                    }, 'key-op key-back'))
                }
                rows.push(row)
                const t = this.taken
                if (t?.id === a.id) {
                    rows.push(el('div', {className: 'key-taken'}, `${shown(t.combo)} is “${t.of.label}”. `,
                        el('button', {textContent: 'Take it from there', onclick: () => {
                            for (let o; (o = keys.action(t.combo, t.id));) keys.give(o.id, keys.of(o.id).filter(k => k !== t.combo))
                            this.taken = null
                            this.put(t.id, t.at, t.combo)
                            this.render()
                        }}), el('button', {textContent: 'Leave it', onclick: () => this.wait(null)})))
                }
            }
            if (!rows.length) rows.push(el('div', {className: 'key-taken', textContent: 'No action or key like that'}))
            const top = this.rows.scrollTop
            this.rows.replaceChildren(...rows)
            this.rows.scrollTop = top
        }
    }

    return {Keys, List, baseOf, comboOf, read, shown}
})()
