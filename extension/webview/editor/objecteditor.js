'use strict'

/**
 * The object editor, a panel over the view: a kind's objects (the game's,
 * changed by the map or not, and the map's own), searched; the one picked's
 * fields, each its value (the map's change, else the game's) set as it's
 * typed, empty for the game's again; New (a custom object based on the one
 * picked), Delete (a custom one; a standard one's changes). The editor's
 * process does each (`editor/src/objdata.rs`) and sends the list again;
 * this only shows and asks.
 */
const EditorObjectEditor = (() => {
    const KINDS = ['Units', 'Items', 'Destructables', 'Doodads', 'Abilities', 'Buffs', 'Upgrades']
    /** The map's `assets.bni` as kinds: its models, its textures (the editor's `ASSET_MODELS`, `ASSET_TEXTURES`). */
    const ASSET_MODELS = 100, ASSET_TEXTURES = 101
    /** The game's own models and icons to choose from (`GAME_MODELS`, `GAME_ICONS`), groups and all. */
    const GAME_MODELS = 102, GAME_ICONS = 103
    /** The group of the map's own files among them. */
    const MAPS = 'This map'
    /** A file as it's compared: a model's `.mdl` and `.mdx` are one. */
    const sameFile = p => p.trim().replace(/\//g, '\\').toLowerCase().replace(/\.md[lx]$/, '')
    /**
     * The fields that are angles: the unit the game takes, what the dial
     * gives. A doodad's and a destructable's lean is in radians, whatever
     * "(degrees)" its name says; a unit's in degrees (tried in 1.26a on a
     * slope of 45°).
     */
    const ANGLES = {
        ...Object.fromEntries(['dmap', 'dmar', 'bmap', 'bmar'].map(f => [f, ['rad', 'lean']])),
        umxp: ['deg', 'lean'],
        umxr: ['deg', 'lean'],
        dfxr: ['deg', 'turn'],
        bfxr: ['deg', 'turn'],
        uprw: ['deg', 'half'],
    }
    /** The kinds' icons (Font Awesome's), in `KINDS`' order. */
    const KIND_ICONS = ['chess-rook', 'gem', 'tree', 'mountain-sun', 'wand-sparkles', 'hand-sparkles', 'angles-up']
    /**
     * A button of an icon, its tooltip the page's (`data-tip`: its name,
     * `data-key` its key, `data-more` what it does).
     */
    const iconButton = (icon, tip, more, onclick, key) => {
        const b = document.createElement('button')
        b.className = 'obj-tool'
        b.innerHTML = `<i class="fa-solid fa-${icon}"></i>`
        b.dataset.tip = tip
        if (more) b.dataset.more = more
        if (key) b.dataset.key = key
        b.setAttribute('aria-label', tip)
        b.onclick = onclick
        return b
    }
    /**
     * The list's filters, World Editor's tree's places: melee or campaign
     * (units), heroes (units, abilities), buildings (units), a race (units,
     * abilities, buffs, upgrades; Neutral: any other). Each a token
     * (`what:name`); none of a kind of them chosen: all of it shown. The
     * map's own and the game's changed (`state:`, `STATES`' index) are
     * switches over them.
     */
    const FILTERS = [
        {token: 'mode:Melee', tip: 'Melee', more: "Melee's objects", icon: 'shield-halved', kinds: [0]},
        {token: 'mode:Campaign', tip: 'Campaign', more: "The campaign's objects", icon: 'book-open', kinds: [0]},
        {token: 'what:Heroes', tip: 'Heroes', icon: 'crown', kinds: [0, 4]},
        {token: 'what:Buildings', tip: 'Buildings', icon: 'house', kinds: [0]},
        {token: 'race:human', tip: 'Human', art: 'ReplaceableTextures\\CommandButtons\\BTNFootman.blp', kinds: [0, 4, 5, 6]},
        {token: 'race:orc', tip: 'Orc', art: 'ReplaceableTextures\\CommandButtons\\BTNGrunt.blp', kinds: [0, 4, 5, 6]},
        {token: 'race:undead', tip: 'Undead', art: 'ReplaceableTextures\\CommandButtons\\BTNGhoul.blp', kinds: [0, 4, 5, 6]},
        {token: 'race:nightelf', tip: 'Night Elf', art: 'ReplaceableTextures\\CommandButtons\\BTNArcher.blp', kinds: [0, 4, 5, 6]},
        {token: 'race:naga', tip: 'Naga', art: 'ReplaceableTextures\\CommandButtons\\BTNNagaMyrmidon.blp', kinds: [0, 4, 5, 6]},
        {token: 'race:neutral', tip: 'Neutral', more: 'Creeps, critters, commoners, demons, others', art: 'ReplaceableTextures\\CommandButtons\\BTNFurbolg.blp', kinds: [0, 4, 5, 6]},
    ]
    const RACES = ['human', 'orc', 'undead', 'nightelf', 'naga']
    /** Whether object `o` has filter token `t`. */
    const has = (o, t) => {
        const [what, v] = t.split(':')
        if (what === 'state') return o.state === Number(v)
        if (what === 'race') return (RACES.includes(o.race) ? o.race : 'neutral') === v
        return o.group.split(' · ').includes(v)
    }
    /** The kinds whose objects have icons (the icon view). */
    const ICON_KINDS = [0, 1, 4, 5, 6]

    /** World Editor's names of the metadata's categories. */
    const CATEGORIES = {
        abil: 'Abilities', art: 'Art', combat: 'Combat', data: 'Data', editor: 'Editor', move: 'Movement', path: 'Pathing',
        sound: 'Sound', stats: 'Stats', tech: 'Techtree', text: 'Text',
    }
    const STATES = ['', 'changed', 'custom']
    /** The kinds (`KINDS`' indices) a field type names objects of (`objdata::id_kinds`). */
    const ID_KINDS = {
        abilityList: [4], heroAbilityList: [4], abilCode: [4], abilityCode: [4],
        unitList: [0], unitCode: [0], itemList: [1], itemCode: [1], upgradeList: [6], upgradeCode: [6],
        buffList: [5], buffCode: [5], effectList: [5], techList: [0, 6, 1], destructableList: [2], destructableCode: [2],
    }
    /** The lists a field of type `ty` is picked from (none: typed). */
    /** The file a field of type `ty` names, as `data-drop` says it. */
    const dropOf = ty => /^model/i.test(ty) ? 'model' : ['icon', 'texture', 'pathingTexture'].includes(ty) ? 'texture' : ''
    const pickKinds = ty => /^model/i.test(ty) ? [ASSET_MODELS, GAME_MODELS] : ty === 'icon' ? [ASSET_TEXTURES, GAME_ICONS] : ID_KINDS[ty]

    /** An icon (`ImageData`) drawn on a canvas, its size. */
    const paint = (canvas, image) => {
        if (!image) return
        canvas.width = image.width
        canvas.height = image.height
        canvas.getContext('2d').putImageData(image, 0, 0)
        canvas.dataset.painted = '1'
    }

    const el = (tag, props = {}, ...children) => {
        const e = Object.assign(document.createElement(tag), props)
        e.append(...children)
        return e
    }

    class Panel {
        /**
         * @param root the panel's element
         * @param send sends a frame
         * @param encode the protocol's encoders
         * @param said what the panel shows, for the tests (`vscode.postMessage`)
         */
        constructor(root, send, encode, said) {
            this.root = root
            this.send = send
            this.encode = encode
            this.said = said
            this.kind = 0
            this.objects = []
            this.picked = null
            /** The picked one's fields as last sent. */
            this.fields = null
            this.filter = ''
            /** The field types' values (`ObjectEnums`), by type. */
            this.enums = new Map()
            /** Each kind's objects as last listed, by kind. */
            this.lists = new Map()
            /** The object copied: {kind, id}. */
            this.copied = null
            /** The id picker's Custom only. */
            this.pickCustom = false
            /** The id picker open: {kinds, update}. */
            this.picker = null
            /** The model shown in the window of files: {canvas, path, model (-1: not here), floats}. */
            this.looked = null
            /** That window's group, models' and icons'. */
            this.fileGroups = {}
            /** Icons by path (`null`: none), and the canvases waiting for them. */
            this.icons = new Map()
            /** World Editor's View > Display Values as Raw Data (Ctrl+D): ids, not names; every value as it's stored. */
            this.raw = false
            /** The list's filters chosen (`FILTERS`' tokens), the kind's. */
            this.only = new Set()
            /** The list as icons, not names (World Editor's View > Display Icons). */
            this.iconView = false
            /** The list's categories closed (`kind:group`): kept by the page between runs (`onFold`). */
            this.closed = new Set()
            /** While searching all are open: those closed since, till the search changes. */
            this.closedFound = new Set()
            this.onFold = null
            /** Icons asked for, sent together. */
            this.asking = []
            this.build()
        }

        build() {
            this.tabs = el('div', {className: 'obj-tabs'})
            KINDS.forEach((name, k) => {
                this.tabs.append(iconButton(KIND_ICONS[k], name, null, () => this.showKind(k)))
            })
            this.filterBar = el('div', {className: 'obj-filters'})
            const only = (state, label, more) => {
                const s = onlySwitch(label, more, on => {
                    if (on) this.only.add(`state:${state}`)
                    else this.only.delete(`state:${state}`)
                    this.renderList()
                })
                s.dataset.token = `state:${state}`
                return s
            }
            this.states = [only(2, 'Custom only', "The map's own objects; Changed only on too: either"), only(1, 'Changed only', "The game's objects the map changes; Custom only on too: either")]
            this.statesBar = el('div', {className: 'obj-states'}, ...this.states)
            this.viewButton = iconButton('table-cells', 'Icons', 'The list as icons, or as names', () => {
                this.iconView = !this.iconView
                this.renderList()
            })
            this.search = el('input', {type: 'search', placeholder: 'Search', className: 'obj-search'})
            this.search.oninput = () => {
                this.filter = this.search.value
                this.closedFound.clear()
                this.renderList()
            }
            this.foldButton = iconButton('square-minus', 'Close All', '', () => {
                const open = [...this.list.querySelectorAll('.obj-group')].map(g => g.dataset.group)
                const shut = this.shut
                const all = open.every(g => shut.has(g))
                for (const g of open) all ? shut.delete(g) : shut.add(g)
                this.folded()
            })
            this.list = el('div', {className: 'obj-list'})
            this.newButton = iconButton('plus', 'New', 'A custom object based on the one picked', () => {
                if (!this.picked) return
                // The new one comes picked (its fields with the list): the
                // one not among these (an answer on its way is another's).
                this.pendingNew = new Set(this.objects.map(o => o.id))
                this.send(this.encode.objectNew(this.kind, this.base()))
            })
            this.deleteButton = iconButton('trash', 'Delete', 'A custom object taken away; a standard one\'s changes taken out', () => this.picked && this.send(this.encode.objectDelete(this.kind, this.picked)))
            this.copyButton = iconButton('copy', 'Copy', 'The one picked, to paste as a new one', () => {
                if (!this.picked) return
                this.copied = {kind: this.kind, id: this.picked}
                this.renderList()
            })
            this.pasteButton = iconButton('paste', 'Paste', 'A new one, a copy of the one copied (its base, its changes)', () => {
                if (this.copied?.kind !== this.kind) return
                // The one that comes not among these.
                this.pendingNew = new Set(this.objects.map(o => o.id))
                this.send(this.encode.objectNew(this.kind, this.copied.id))
            })
            this.rawButton = iconButton('code', 'Raw data', 'Values displayed as raw data: ids, not names; each as it\'s stored', () => this.setRaw(!this.raw), 'Ctrl+D')
            // World Editor's File > Export and Import: the kind's file, by VS Code's dialogs.
            this.exportButton = iconButton('file-export', 'Export…', "This kind's object data written to a file (.w3u …), the map's strings as their text", () => this.said({dialog: 'export', kind: this.kind}))
            this.importButton = iconButton('file-import', 'Import…', "A file's object data (.w3u …) in place of this kind's", () => this.said({dialog: 'import', kind: this.kind}))
            this.title = el('div', {className: 'obj-title'})
            this.table = el('div', {className: 'obj-fields'})
            // Ctrl+D: raw data on and off, as in World Editor.
            this.root.addEventListener('keydown', e => {
                if ((e.ctrlKey || e.metaKey) && e.code === 'KeyD') {
                    e.preventDefault()
                    this.setRaw(!this.raw)
                }
            })
            this.root.tabIndex = -1
            this.root.append(
                el('div', {className: 'obj-side'}, this.tabs, this.filterBar, this.search, this.statesBar, this.list, el('div', {className: 'obj-buttons'}, this.newButton, this.copyButton, this.pasteButton, this.deleteButton, this.exportButton, this.importButton, this.rawButton)),
                el('div', {className: 'obj-main'}, this.title, this.table),
            )
        }

        open() {
            this.root.hidden = false
            this.showKind(this.kind)
        }

        close() {
            this.closePicker()
            this.root.hidden = true
        }

        get isOpen() {
            return !this.root.hidden
        }

        /** Raw data (ids, values as stored) on or off. */
        setRaw(on) {
            this.raw = on
            this.rawButton.classList.toggle('on', on)
            this.renderList()
            this.renderFields()
        }

        /** The picked one's base: its own id for one of the game's. */
        base() {
            return this.fields?.id === this.picked ? this.fields.base : this.picked
        }

        showKind(k) {
            if (k !== this.kind) {
                this.kind = k
                this.picked = null
                this.fields = null
                // (The map's own only: whatever the kind.)
                for (const t of this.only) if (!t.startsWith('state:')) this.only.delete(t)
            }
            for (const [i, b] of [...this.tabs.children].entries()) b.classList.toggle('on', i === k)
            this.renderFilters()
            this.send(this.encode.objectList(k))
        }

        /** The categories closed now: while searching, only those closed in what's found. */
        get shut() {
            return this.filter.trim() ? this.closedFound : this.closed
        }

        /** A category closed or opened: the list again, what's closed kept. */
        folded() {
            this.renderList()
            if (this.shut === this.closed) this.onFold?.([...this.closed])
        }

        /** Object `id`'s category opened, if it's closed. */
        unfold(id) {
            // (The kind's list as last sent: `objects` may still be another's.)
            const o = (this.lists.get(this.kind) ?? this.objects).find(o => o.id === id)
            if (!o || !this.shut.delete(`${this.kind}:${o.group}`)) return
            if (this.shut === this.closed) this.onFold?.([...this.closed])
        }

        pick(id) {
            this.picked = id
            this.unfold(id)
            this.renderList()
            this.list.querySelector('.obj-row.on')?.scrollIntoView({block: 'center'})
            this.send(this.encode.objectAsk(this.kind, id))
        }

        /**
         * Object `id` shown and picked, of the first of `kinds` (the
         * kinds' indexes, in order) whose list has it: the lists not
         * here yet asked for first. No `id`: the first kind's list shown.
         */
        showObject(kinds, id) {
            this.open()
            this.wanted = {kinds, id}
            for (const k of kinds) if (!this.lists.has(k)) this.send(this.encode.objectList(k))
            this.showWanted()
        }

        /** The object `showObject` wants, once the lists before it are here. */
        showWanted() {
            if (!this.wanted) return
            const {kinds, id} = this.wanted
            if (id == null) {
                this.wanted = null
                this.showKind(kinds[0])
                return
            }
            for (const k of kinds) {
                const list = this.lists.get(k)
                if (!list) return
                if (list.some(o => o.id === id)) {
                    this.wanted = null
                    this.filter = ''
                    this.search.value = ''
                    this.closedFound.clear()
                    // (Whatever the filters: it's what's asked for.)
                    this.only.clear()
                    this.showKind(k)
                    this.pick(id)
                    return
                }
            }
            this.wanted = null
        }

        /** A kind's objects (`objectList`): shown; the picked one's fields asked again. */
        setList(msg) {
            this.lists.set(msg.objectKind, msg.objects)
            this.showWanted()
            this.picker?.update()
            if (msg.objectKind !== this.kind) return
            this.objects = msg.objects
            if (this.picked && !this.objects.some(o => o.id === this.picked)) {
                this.picked = null
                this.fields = null
            }
            this.renderList()
            if (this.picked) {
                this.list.querySelector('.obj-row.on')?.scrollIntoView({block: 'center'})
                this.send(this.encode.objectAsk(this.kind, this.picked))
            } else this.renderFields()
        }

        /** The kind's filters' buttons (`FILTERS`), the icon view's. */
        renderFilters() {
            const buttons = FILTERS.filter(f => f.kinds.includes(this.kind)).map(f => {
                const b = iconButton(f.icon || 'question', f.tip, f.more ? `${f.more}; none chosen: all` : 'None chosen: all', () => {
                    if (!this.only.delete(f.token)) this.only.add(f.token)
                    b.classList.toggle('on', this.only.has(f.token))
                    this.renderList()
                })
                if (f.art) b.replaceChildren(this.iconCanvas(f.art, 'obj-filter-art'))
                b.dataset.token = f.token
                b.classList.toggle('on', this.only.has(f.token))
                return b
            })
            this.viewButton.disabled = !ICON_KINDS.includes(this.kind)
            // The places' on a line with the view's, the races' under it.
            const races = buttons.filter(b => b.dataset.token.startsWith('race:'))
            const rows = [el('div', {className: 'obj-tabs'}, ...buttons.filter(b => !races.includes(b)), el('span', {className: 'obj-gap'}), this.foldButton, this.viewButton)]
            if (races.length) rows.push(el('div', {className: 'obj-tabs'}, ...races))
            this.filterBar.replaceChildren(...rows)
        }

        /** A canvas of the icon at `path`: drawn now, or when it's read (asked once). */
        iconCanvas(path, className) {
            const key = path.toLowerCase()
            const canvas = el('canvas', {className: `obj-icon ${className}`, width: 32, height: 32})
            canvas.dataset.path = key
            const image = this.icons.get(key)
            if (image) paint(canvas, image)
            else if (image === undefined) {
                this.icons.set(key, null)
                if (!this.asking.length) queueMicrotask(() => this.send(this.encode.icons(this.asking.splice(0).map(p => [255, p]))))
                this.asking.push(path)
            }
            return canvas
        }

        renderList() {
            const words = this.filter.toLowerCase().split(/\s+/).filter(Boolean)
            // A filter's kind (melee or campaign, heroes or buildings, a
            // race) any of its chosen ones; none chosen: any.
            const chosen = [...this.only].filter(t => t.startsWith('state:') || FILTERS.some(f => f.token === t && f.kinds.includes(this.kind)))
            const by = new Map()
            for (const t of chosen) by.set(t.split(':')[0], [...(by.get(t.split(':')[0]) || []), t])
            const states = by.get('state')
            by.delete('state')
            const found = this.objects.filter(o => words.every(w => `${o.name} ${o.id} ${o.group}`.toLowerCase().includes(w)) && [...by.values()].every(ts => ts.some(t => has(o, t))))
            for (const s of this.states) s.show(this.only.has(s.dataset.token), found.filter(o => has(o, s.dataset.token)).length)
            const shown = states ? found.filter(o => states.some(t => has(o, t))) : found
            const icons = this.iconView && ICON_KINDS.includes(this.kind)
            this.viewButton.classList.toggle('on', icons)
            this.list.classList.toggle('icons', icons)
            // Under their places in World Editor's tree (`Melee · Human · Units`).
            const rows = []
            let group = null
            let cells = null
            // Each with how many it has: closed, it's what tells they're there.
            const many = new Map()
            for (const o of shown) many.set(o.group, (many.get(o.group) ?? 0) + 1)
            const shut = this.shut
            let closed = false
            for (const o of shown) {
                if (o.group !== group) {
                    group = o.group
                    const key = `${this.kind}:${group}`
                    closed = shut.has(key)
                    const head = el('div', {className: 'obj-group', tabIndex: 0, title: closed ? 'Click to open' : 'Click to close'},
                        el('i', {className: `fa-solid fa-chevron-${closed ? 'right' : 'down'}`}),
                        el('span', {className: 'obj-group-name', textContent: group || 'Other'}),
                        el('span', {className: 'obj-group-count', textContent: String(many.get(group))}))
                    head.dataset.group = key
                    head.setAttribute('role', 'button')
                    head.setAttribute('aria-expanded', String(!closed))
                    const fold = () => {
                        if (!shut.delete(key)) shut.add(key)
                        this.folded()
                        // A long one closed from its middle (its head stays
                        // at the top): the list goes back to it.
                        const now = [...this.list.querySelectorAll('.obj-group')].find(g => g.dataset.group === key)
                        now?.scrollIntoView({block: 'nearest'})
                        now?.focus({preventScroll: true})
                    }
                    head.onclick = fold
                    head.onkeydown = e => {
                        if (e.key !== 'Enter' && e.key !== ' ') return
                        e.preventDefault()
                        fold()
                    }
                    rows.push(head)
                    if (icons && !closed) rows.push(cells = el('div', {className: 'obj-cells'}))
                }
                if (closed) continue
                const named = this.raw ? `${o.id} (${o.name})` : `${o.name} (${o.id})`
                const on = o.id === this.picked ? ' on' : ''
                let row
                if (icons) {
                    row = el('div', {className: `obj-row obj-cell ${STATES[o.state]}${on}`, title: named})
                    if (o.icon) row.append(this.iconCanvas(o.icon, ''))
                    else row.textContent = o.id
                    cells.append(row)
                } else {
                    row = el('div', {className: `obj-row ${STATES[o.state]}${on}`, textContent: named, title: o.group})
                    rows.push(row)
                }
                row.dataset.id = o.id
                row.onclick = () => this.pick(o.id)
                // A right click: the World Editor's Place tool takes it
                // (units, items, destructables, doodads).
                if (this.kind < 4) {
                    row.oncontextmenu = e => {
                        e.preventDefault()
                        this.pick(o.id)
                        this.onPlace?.(this.kind, o.id)
                    }
                    row.title = `${row.title}${row.title ? ' · ' : ''}Right click: place it`
                }
            }
            this.list.replaceChildren(...rows)
            const all = many.size > 0 && [...many.keys()].every(g => shut.has(`${this.kind}:${g}`))
            this.foldButton.disabled = !many.size
            this.foldButton.dataset.tip = all ? 'Open All' : 'Close All'
            this.foldButton.dataset.more = all ? "Every category of the list opened" : 'Every category of the list closed, its name and count left'
            this.foldButton.setAttribute('aria-label', this.foldButton.dataset.tip)
            this.foldButton.firstElementChild.className = `fa-solid fa-square-${all ? 'plus' : 'minus'}`
            this.newButton.disabled = this.deleteButton.disabled = this.copyButton.disabled = !this.picked
            this.pasteButton.disabled = this.copied?.kind !== this.kind
            this.pasteButton.title = this.copied ? `A new one, a copy of ${this.copied.id}` : 'Copy one first'
            this.report()
        }

        /** The field types' values (`objectEnums`). */
        setEnums(list) {
            this.enums = new Map(list.map(e => [e.ty, e]))
            if (this.fields) this.renderFields()
        }

        /** An icon read (`icons`, kind 255): drawn where it's shown. */
        setIcon(path, image) {
            this.icons.set(path.toLowerCase(), image)
            for (const c of this.root.querySelectorAll('canvas.obj-icon')) if (c.dataset.path === path.toLowerCase()) paint(c, image)
            this.report()
        }

        /**
         * The control of a field: what it is by its type (a checkbox, a
         * choice, a list's checkboxes, text), sending `value` as text.
         */
        control(r, send) {
            // Raw data: every value as text, as it's stored.
            const values = this.raw ? undefined : this.enums.get(r.ty)
            if (r.ty === 'bool' && !this.raw) {
                const box = el('input', {type: 'checkbox', checked: r.value.trim() === '1'})
                box.onchange = () => send(box.checked ? '1' : '0')
                return box
            }
            if (values && !values.multi) {
                const select = el('select', {className: 'obj-value'})
                const known = values.values.some(([v]) => v === r.value)
                select.append(...(known ? [] : [[r.value, r.value || '(none)']]).concat(values.values).map(([v, name]) => el('option', {value: v, textContent: name})))
                select.value = r.value
                select.onchange = () => send(select.value)
                return select
            }
            if (values) {
                // A list: a checkbox each; what isn't one of them kept.
                const now = r.value.split(',').map(v => v.trim()).filter(Boolean)
                const others = now.filter(v => !values.values.some(([x]) => x.toLowerCase() === v.toLowerCase()))
                const boxes = el('div', {className: 'obj-flags'})
                for (const [v, name] of values.values) {
                    const box = el('input', {type: 'checkbox', checked: now.some(x => x.toLowerCase() === v.toLowerCase())})
                    box.dataset.value = v
                    box.onchange = () => send([...boxes.querySelectorAll('input:checked')].map(b => b.dataset.value).concat(others).join(','))
                    boxes.append(el('label', {}, box, name))
                }
                return boxes
            }
            const input = el('input', {type: 'text', value: r.value, className: 'obj-value'})
            const drop = dropOf(r.ty)
            if (drop) input.dataset.drop = /List$/.test(r.ty) ? `${drop} list` : drop
            let timer = 0
            input.oninput = () => {
                clearTimeout(timer)
                timer = setTimeout(() => send(input.value), 400)
            }
            const angle = this.raw ? undefined : ANGLES[r.field]
            if (angle) return angleInput(input, ...angle)
            const model = /^model/i.test(r.ty)
            const kinds = this.raw ? undefined : pickKinds(r.ty)
            const hint = this.raw ? '' : r.hint
            if (!hint && r.ty !== 'icon' && !kinds && !model) return input
            const box = el('div', {className: 'obj-value-box'}, input)
            if (kinds) {
                // The objects to pick from, by name.
                const pick = el('button', {className: 'obj-pick', textContent: '…', title: kinds[0] >= ASSET_MODELS ? `Pick from the game's ${model ? 'models' : 'icons'} and the map's own` : 'Pick from the list'})
                pick.onclick = () => this.openPicker(r, kinds, send)
                box.classList.add('with-pick')
                box.prepend(el('div', {className: 'obj-pick-row'}, input, pick))
            }
            if (model) {
                // A model's path: opened in the model viewer (the game's
                // files, the project's over them; no extension: .mdx).
                const view = el('button', {className: 'obj-pick obj-model', title: 'Open in the model viewer'})
                view.innerHTML = '<i class="fa-solid fa-eye"></i>'
                view.onclick = () => {
                    const name = input.value.split(',')[0].trim()
                    if (name) this.said({openModel: /\.md[xl]$/i.test(name) ? name : `${name}.mdx`})
                }
                const row = box.querySelector('.obj-pick-row')
                if (row) row.append(view)
                else {
                    box.classList.add('with-pick')
                    box.prepend(el('div', {className: 'obj-pick-row'}, input, view))
                }
            }
            if (hint) box.append(el('div', {className: 'obj-hint', textContent: hint}))
            if (r.ty === 'icon' && r.value.trim()) {
                const path = r.value.split(',')[0].trim()
                const canvas = el('canvas', {className: 'obj-icon', width: 32, height: 32})
                canvas.dataset.path = path.toLowerCase()
                const image = this.icons.get(path.toLowerCase())
                if (image) paint(canvas, image)
                else if (image === undefined) {
                    this.icons.set(path.toLowerCase(), null)
                    this.send(this.encode.icons([[255, path]]))
                }
                box.prepend(canvas)
                box.classList.add('with-icon')
            }
            return box
        }

        /**
         * The id picker of field `r`: the objects of `kinds` searched, a
         * click adding one to its list or taking it out (a list's type),
         * or setting it (one id's).
         */
        openPicker(r, kinds, send) {
            this.closePicker()
            if (kinds[0] >= ASSET_MODELS) return this.openFiles(r, kinds, send)
            const multi = /List$/.test(r.ty)
            let now = r.value.split(',').map(v => v.trim()).filter(Boolean)
            const search = el('input', {type: 'search', placeholder: 'Search', className: 'obj-search'})
            const list = el('div', {className: 'obj-list'})
            const only = onlySwitch('Custom only', "The map's own objects, not the game's", on => {
                this.pickCustom = on
                update()
            })
            const done = el('button', {textContent: 'Done', onclick: () => this.closePicker()})
            const box = el('div', {className: 'obj-picker'}, el('div', {className: 'obj-title', textContent: r.name}), search, only, list, done)
            let filled = {made: 0}
            const update = same => {
                const words = search.value.toLowerCase().split(/\s+/).filter(Boolean)
                const rows = []
                let custom = 0
                for (const k of kinds) {
                    const objects = this.lists.get(k)
                    if (!objects) continue
                    for (const o of objects) {
                        if (!words.every(w => `${o.name} ${o.id} ${o.group}`.toLowerCase().includes(w))) continue
                        if (o.state === 2) custom++
                        else if (this.pickCustom) continue
                        rows.push(o)
                    }
                }
                only.show(!!this.pickCustom, custom)
                filled = rowsByScroll(list, rows, o => {
                        const on = now.includes(o.id)
                        const row = el('div', {className: `obj-row ${STATES[o.state]}${on ? ' on' : ''}`, textContent: `${o.name} (${o.id})`, title: o.group})
                        row.dataset.id = o.id
                        row.onclick = () => {
                            now = multi ? (on ? now.filter(x => x !== o.id) : [...now, o.id]) : [o.id]
                            send(now.join(','))
                            update(true)
                            if (!multi) this.closePicker()
                        }
                        return row
                }, same ? filled.made : 0)
                if (!rows.length) list.append(el('div', {className: 'obj-hint', textContent: 'None'}))
            }
            search.oninput = () => update()
            this.picker = {box, update, field: r.field}
            this.root.append(box)
            for (const k of kinds) if (!this.lists.has(k)) this.send(this.encode.objectList(k))
            update()
            search.focus()
        }

        closePicker() {
            this.picker?.box.remove()
            this.picker = null
            this.looked = null
        }

        /**
         * The window of files a field `r` (a model, an icon) is picked from:
         * the map's own and the game's, in World Editor's groups, searched by
         * name and path. Icons as a grid, a click takes one; a model clicked
         * is shown turning beside the list (arrows go through them), a double
         * click, Enter or Use takes it.
         */
        openFiles(r, kinds, send) {
            const models = kinds[0] === ASSET_MODELS
            const multi = /List$/.test(r.ty)
            let now = r.value.split(',').map(v => v.trim()).filter(Boolean)
            const search = el('input', {type: 'search', placeholder: 'Search by name or path', className: 'obj-search'})
            const list = el('div', {className: `obj-list${models ? '' : ' icons'}`, tabIndex: 0})
            const key = models ? 'models' : 'icons'
            const groups = groupChoice(g => {
                this.fileGroups[key] = g
                update()
            })
            let shown = null
            let filled = {made: 0}
            let items = []
            const use = o => {
                const on = now.some(v => sameFile(v) === sameFile(o.id))
                now = multi ? (on ? now.filter(v => sameFile(v) !== sameFile(o.id)) : [...now, o.id]) : [o.id]
                send(now.join(','))
                if (multi) update(true)
                else this.closePicker()
            }
            const canvas = el('canvas', {className: 'preview'})
            const named = el('div', {className: 'obj-title'})
            const path = el('div', {className: 'obj-hint'})
            const useButton = el('button', {textContent: 'Use', disabled: true, onclick: () => shown && use(shown)})
            const look = o => {
                shown = o
                named.textContent = o.name
                path.textContent = o.id
                useButton.disabled = false
                if (models) {
                    this.looked = {canvas, path: o.id, model: -1, floats: null}
                    canvas.width = canvas.width
                    this.send(this.encode.modelAsk(o.id))
                }
                for (const c of list.querySelectorAll('.looked')) c.classList.remove('looked')
                list.querySelector(`[data-id="${CSS.escape(o.id)}"]`)?.classList.add('looked')
            }
            const done = el('button', {textContent: 'Close', onclick: () => this.closePicker()})
            const box = el('div', {className: `obj-picker files${models ? ' models' : ''}`},
                el('div', {className: 'obj-title', textContent: r.name}), el('div', {className: 'obj-files-head'}, search, groups),
                el('div', {className: 'obj-files'}, list, ...(models ? [el('div', {className: 'obj-look'}, canvas, named, path)] : [])),
                ...(models ? [] : [el('div', {className: 'obj-said'}, named, path)]),
                el('div', {className: 'obj-files-foot'}, ...(models ? [useButton] : []), done))
            if (models) this.onPreview?.(canvas)
            const cell = o => {
                const on = now.some(v => sameFile(v) === sameFile(o.id)) ? ' on' : ''
                const mark = shown?.id === o.id ? ' looked' : ''
                const title = `${o.name}\n${o.id}${o.group ? `\n${o.group}` : ''}`
                let row
                if (models) {
                    const file = sameFile(o.id).split('\\').pop()
                    row = el('div', {className: `obj-row ${STATES[o.state]}${on}${mark}`, title}, o.name, ...(o.state === 2 ? [] : [el('span', {className: 'obj-file', textContent: file})]))
                    row.onclick = () => look(o)
                    row.ondblclick = () => use(o)
                } else {
                    row = el('div', {className: `obj-cell ${STATES[o.state]}${on}${mark}`, title})
                    row.dataset.icon = o.icon
                    seen.observe(row)
                    row.onclick = () => use(o)
                    row.onmouseenter = () => look(o)
                }
                row.dataset.id = o.id
                return row
            }
            // (An icon asked for when its cell comes into view.)
            const seen = new IntersectionObserver(met => {
                for (const m of met) if (m.isIntersecting && !m.target.firstChild) m.target.append(this.iconCanvas(m.target.dataset.icon, ''))
            }, {root: list, rootMargin: '100px'})
            const update = same => {
                const words = search.value.toLowerCase().split(/\s+/).filter(Boolean)
                const counts = new Map([[MAPS, 0]])
                const found = []
                for (const k of kinds) {
                    for (const o of this.lists.get(k) ?? []) {
                        if (!words.every(w => `${o.name} ${o.id} ${o.group}`.toLowerCase().includes(w))) continue
                        const group = k >= GAME_MODELS ? o.group : MAPS
                        counts.set(group, (counts.get(group) ?? 0) + 1)
                        found.push({o, group})
                    }
                }
                const group = this.fileGroups[key] ?? ''
                groups.show(counts, group)
                items = found.filter(f => !group || f.group === group)
                seen.disconnect()
                // The one the field has, in view at first.
                const at = same ? -1 : items.findIndex(f => now.some(v => sameFile(v) === sameFile(f.o.id)))
                if (!same) list.scrollTop = 0
                let head = ''
                filled = rowsByScroll(list, items, f => {
                    if (f.group === head) return cell(f.o)
                    head = f.group
                    const both = document.createDocumentFragment()
                    both.append(el('div', {className: 'obj-group', textContent: head}), cell(f.o))
                    return both
                }, same ? filled.made : at + 50)
                if (!items.length) {
                    const none = !kinds.every(k => this.lists.has(k)) ? 'Reading the game\'s files …'
                        : group === MAPS && !words.length ? "The map's assets.bni has none: WC3: Add Asset from WarRaft puts one there" : 'None'
                    list.append(el('div', {className: 'obj-hint', textContent: none}))
                }
                if (at >= 0 && !shown && !words.length) {
                    look(items[at].o)
                    list.querySelector('.looked')?.scrollIntoView({block: 'center'})
                }
            }
            search.oninput = () => update()
            if (models) box.onkeydown = e => {
                const step = {ArrowDown: 1, ArrowUp: -1}[e.key]
                if (e.target === groups) return
                if (step && items.length) {
                    e.preventDefault()
                    const i = items.findIndex(f => f.o.id === shown?.id)
                    const to = Math.max(0, Math.min(items.length - 1, i + step))
                    look(items[to].o)
                    const row = list.querySelector('.looked')
                    row?.scrollIntoView({block: 'nearest'})
                } else if (e.key === 'Enter' && shown && e.target !== done && e.target !== useButton) {
                    e.preventDefault()
                    use(shown)
                }
            }
            this.picker = {box, update: () => update(!!items.length), field: r.field}
            this.root.append(box)
            // (The map's every time: their file may have changed.)
            for (const k of kinds) if (k < GAME_MODELS || !this.lists.has(k)) this.send(this.encode.objectList(k))
            update()
            search.focus()
        }

        /** The model asked for (`modelAsk`) is here: shown, if it's still the one. */
        modelShown({path, model}) {
            if (this.looked?.path === path) this.looked.model = model
        }

        /** The page's models all anew: the one looked at asked for again. */
        lookAgain() {
            if (!this.looked) return
            this.looked.model = -1
            this.send(this.encode.modelAsk(this.looked.path))
        }

        /** An id picked in field `field`'s picker (for the tests): as a click would, once listed. */
        pickId(field, level, id) {
            const r = this.fields?.fields.find(r => r.field === field && r.level === (level ?? 0))
            const kinds = r && pickKinds(r.ty)
            if (!kinds) return
            const [kind, objectId] = [this.kind, this.fields.id]
            this.openPicker(r, kinds, value => this.send(this.encode.objectSet(kind, objectId, r.field, r.level, r.column, value)))
            const end = Date.now() + 10000
            const click = () => {
                const row = this.picker?.box.querySelector(`[data-id="${CSS.escape(id)}"]`)
                if (row) (row.ondblclick ?? row.onclick)()
                else if (Date.now() < end) setTimeout(click, 100)
            }
            click()
        }

        /** The picked one's fields (`objectFields`). */
        setFields(msg) {
            if (this.pendingNew && msg.objectKind === this.kind && !this.pendingNew.has(msg.id)) {
                this.pendingNew = null
                this.picked = msg.id
                this.unfold(msg.id)
                this.renderList()
            }
            if (msg.objectKind !== this.kind || msg.id !== this.picked) return
            this.fields = msg
            this.renderFields()
        }

        renderFields() {
            const f = this.fields
            if (!f || !f.fields.length) {
                this.title.textContent = this.picked ? `${this.picked}: no fields` : 'Pick an object'
                this.table.replaceChildren()
                this.report()
                return
            }
            const own = f.id !== f.base ? ` · based on ${f.base}` : ''
            this.title.textContent = `${f.name} (${f.id})${own}${f.levels > 1 ? ` · ${f.levels} levels` : ''}`
            // A field being typed in keeps what's typed.
            const active = document.activeElement
            const angle = this.table.querySelector('.kit-angle.turning') ?? active?.closest?.('.kit-angle')
            const focused = angle?.dataset.key ?? active?.dataset?.key
            const rows = []
            let category = null
            for (const r of f.fields) {
                if (r.category !== category) {
                    category = r.category
                    rows.push(el('div', {className: 'obj-category', textContent: CATEGORIES[category] ?? (category || 'Other')}))
                }
                const key = `${r.field}:${r.level}:${r.column}`
                // Raw data: the field's id (and its level).
                const label = this.raw ? (r.level ? `${r.field} (${r.level})` : r.field) : r.level ? `${r.name} - Level ${r.level}` : r.name
                const name = el('span', {className: 'obj-name', textContent: label, title: `${this.raw ? r.name : r.field} · ${r.ty}${r.changed ? ` · the game's: ${r.default}` : ''}`})
                const [kind, id] = [this.kind, f.id]
                const input = this.control(r, value => this.send(this.encode.objectSet(kind, id, r.field, r.level, r.column, value)))
                input.dataset.key = key
                input.dataset.field = r.field
                input.dataset.level = r.level
                const reset = el('button', {className: 'obj-reset', textContent: '↺', title: `The game's: ${r.default}`, disabled: !r.changed})
                reset.onclick = () => this.send(this.encode.objectSet(this.kind, f.id, r.field, r.level, r.column, ''))
                const row = el('div', {className: `obj-field${r.changed ? ' changed' : ''}`}, name, input, reset)
                if (key === focused) {
                    const old = this.table.querySelector(`[data-key="${CSS.escape(key)}"]`)
                    if (old) row.replaceChild(old, input)
                }
                rows.push(row)
            }
            this.table.replaceChildren(...rows)
            const keep = focused && this.table.querySelector(`[data-key="${CSS.escape(focused)}"]`)
            if (angle && keep) active.focus()
            else keep?.focus()
            this.report()
        }

        /** A field typed (for the tests): as the keyboard would. */
        type(field, level, value) {
            const c = [...this.table.querySelectorAll('[data-field]')].find(i => i.dataset.field === field && Number(i.dataset.level) === (level ?? 0))
            if (!c) return false
            if (c.tagName === 'SELECT') {
                c.value = String(value)
                c.onchange()
            } else if (c.type === 'checkbox') {
                c.checked = String(value) === '1'
                c.onchange()
            } else if (c.classList.contains('obj-flags')) {
                const want = String(value).split(',')
                const boxes = [...c.querySelectorAll('input')]
                boxes.forEach(b => (b.checked = want.includes(b.dataset.value)))
                boxes[0]?.onchange()
            } else {
                const input = c.tagName === 'INPUT' ? c : c.querySelector('input[type=text]')
                input.value = String(value)
                input.oninput()
            }
            return true
        }

        report() {
            const f = this.fields
            this.said({
                kind: this.kind,
                count: this.objects.length,
                custom: this.objects.filter(o => o.state === 2).map(o => o.id),
                changed: this.objects.filter(o => o.state === 1).map(o => o.id),
                picked: f && f.id === this.picked ? {id: f.id, base: f.base, name: f.name, levels: f.levels, fields: f.fields.map(r => [r.field, r.level, r.value, r.changed, r.hint, r.ty])} : null,
                raw: this.raw,
                names: [...this.table.querySelectorAll('.obj-name')].slice(0, 3).map(n => n.textContent),
                rows: [...this.list.querySelectorAll('.obj-row')].slice(0, 2).map(n => n.textContent || n.title),
                shown: this.list.querySelectorAll('.obj-row').length,
                groups: [...this.list.querySelectorAll('.obj-group')].map(g => g.querySelector('.obj-group-name').textContent),
                closed: [...this.list.querySelectorAll('.obj-group[aria-expanded=false]')].map(g => g.querySelector('.obj-group-name').textContent),
                filters: [...this.filterBar.querySelectorAll('[data-token]')].map(b => b.dataset.token),
                only: [...this.only],
                iconView: this.list.classList.contains('icons'),
                listIcons: [...this.list.querySelectorAll('canvas.obj-icon')].filter(c => c.dataset.painted).length,
                controls: {
                    selects: this.table.querySelectorAll('select').length,
                    checkboxes: this.table.querySelectorAll('input[type=checkbox]').length,
                    models: this.table.querySelectorAll('button.obj-model').length,
                    icons: [...this.table.querySelectorAll('canvas.obj-icon')].filter(c => c.dataset.painted).length,
                },
            })
        }
    }

    return {Panel, KINDS}
})()
