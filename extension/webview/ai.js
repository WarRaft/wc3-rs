// The AI Editor's page (`ai-editor.js`): an AI file's text form (`wai-rs`'s
// `text`) read into a model, shown as World Editor's AI Editor's tabs, and
// every change written back as the whole text, as `wai-rs` writes it (the
// same keys, in the same order, only what isn't the default), so the text
// stays the one truth and reads back as the same file.
(() => {
    const vscode = acquireVsCodeApi()
    const root = document.getElementById('root')

    // ---------------------------------------------------------------- text

    /** A JASS string's text (`"a \"b\""`). */
    function unquote(raw) {
        const t = raw.trim()
        if (!t.startsWith('"')) return t
        let out = ''
        for (let i = 1; i < t.length - 1; i++) {
            const c = t[i]
            if (c !== '\\') {
                out += c
                continue
            }
            const n = t[++i]
            out += {n: '\n', r: '\r', t: '\t'}[n] ?? n
        }
        return out
    }

    /** `s` as a JASS string, as `wtg_rs::text::jass_string` writes it. */
    function quote(s) {
        return '"' + s.replace(/[\\"\n\r\t]/g, c => ({'\\': '\\\\', '"': '\\"', '\n': '\\n', '\r': '\\r', '\t': '\\t'})[c]) + '"'
    }

    /** A number: decimal (signed) or `0x` hex, as `wai-rs` reads one. */
    function int(raw) {
        const t = raw.trim()
        return /^0x/i.test(t) ? parseInt(t.slice(2), 16) : parseInt(t, 10) || 0
    }

    const list = raw => raw.split(',').map(s => s.trim())
    const hex = n => '0x' + (n >>> 0).toString(16).toUpperCase().padStart(8, '0')

    /** The text form read: the AI's fields, its sections in order. */
    function parse(text) {
        const ai = {head: {skills: [], waves: []}, conditions: [], build: [], harvest: [], targets: [], groups: [], players: []}
        let section = null
        let item = null
        for (const line of text.split(/\r\n|\r|\n/)) {
            const head = /^\[([^\]]*)\]\s*(?:\/\/.*)?$/.exec(line.trim())
            if (head) {
                section = head[1]
                item = {}
                if (section === 'condition') ai.conditions.push(item)
                else if (section === 'build') ai.build.push(item)
                else if (section === 'harvest') ai.harvest.push(item)
                else if (section === 'target') ai.targets.push(item)
                else if (section === 'group') ai.groups.push(Object.assign(item, {units: []}))
                else if (section === 'player') ai.players.push(item)
                else if (section === 'wai') item = ai.head
                continue
            }
            const eq = line.indexOf('=')
            if (!item || eq < 0 || line.trimStart().startsWith(';') || line.trimStart().startsWith('//')) continue
            const key = line.slice(0, eq).trim()
            const value = line.slice(eq + 1).trim()
            if (section === 'wai') {
                if (key === 'skills') item.skills.push(list(value))
                else if (key === 'wave') item.waves.push(list(value).map(int))
                else if (['workers', 'heroes'].includes(key)) item[key] = list(value)
                else if (key === 'hero_orders') item.hero_orders = list(value).map(int)
                else if (['name', 'map'].includes(key)) item[key] = unquote(value)
                else item[key] = int(value)
            } else if (section === 'group') {
                if (key === 'unit') {
                    const [id, q, m, c] = list(value)
                    item.units.push({id, quantity: int(q), max: int(m), condition: int(c)})
                } else if (key === 'unit_name') item.units.at(-1).condition_name = unquote(value)
                else if (key === 'unit_test') item.units.at(-1).test = value
                else if (key === 'unit_test_end') item.units.at(-1).test_end = int(value)
                else if (key === 'name') item.name = unquote(value)
                else item[key] = int(value)
            } else if (['name', 'condition_name', 'script'].includes(key)) item[key] = unquote(value)
            else if (key === 'test' || key === 'id') item[key] = value
            else if (key === 'creeps') item.creeps = list(value).map(int)
            else item[key] = int(value)
        }
        return ai
    }

    /** An own condition's lines (`prefix` `unit_` for a group's unit). */
    function own(x, prefix) {
        let out = ''
        if (x.condition_name) out += `${prefix}name=${quote(x.condition_name)}\n`
        if (x.test) {
            out += `${prefix === 'condition_' ? '' : prefix}test=${x.test}\n`
            if (x.test_end) out += `${prefix === 'condition_' ? '' : prefix}test_end=${x.test_end}\n`
        }
        return out
    }

    /** The model as `wai_rs::text::to_text` writes it. */
    function write(ai) {
        const h = ai.head
        let out = `[wai]\nversion=${h.version ?? 2}\nname=${quote(h.name ?? '')}\nrace=${h.race ?? 0}\noptions=${hex(h.options ?? 0)}\nworkers=${(h.workers ?? []).join(', ')}\n`
        if (h.conditions_unknown !== undefined && h.conditions_unknown !== 7) out += `conditions_unknown=${h.conditions_unknown}\n`
        out += `heroes=${(h.heroes ?? ['none', 'none', 'none']).join(', ')}\nhero_orders=${(h.hero_orders ?? [100, 0, 0, 0, 0, 0]).join(', ')}\n`
        for (const s of h.skills) out += `skills=${s.join(', ')}\n`
        out += `repeat_waves=${h.repeat_waves ?? 0}\nminimum_forces=${h.minimum_forces ?? 0}\ninitial_delay=${h.initial_delay ?? 0}\n`
        for (const [g, d] of h.waves) out += `wave=${g}, ${d}\n`
        if (h.test_unknown !== undefined && h.test_unknown !== 1) out += `test_unknown=${h.test_unknown}\n`
        out += `game_options=${hex(h.game_options ?? 0)}\ngame_speed=${h.game_speed ?? 0}\nmap=${quote(h.map ?? '')}\n`
        if (h.end) out += `end=${h.end}\n`
        for (const c of ai.conditions) {
            out += `\n[condition]\nindex=${c.index ?? 0}\nname=${quote(c.name ?? '')}\n`
            if (c.test) out += `test=${c.test}\n` + (c.test_end ? `test_end=${c.test_end}\n` : '')
        }
        for (const b of ai.build) {
            out += '\n[build]\n' + (b.tag ? `tag=${b.tag}\n` : '') + (b.what ? `what=${b.what}\n` : '')
            out += `id=${b.id}\ntown=${b.town}\ncondition=${b.condition}\n` + own(b, 'condition_')
        }
        for (const v of ai.harvest) {
            out += '\n[harvest]\n' + (v.tag !== undefined && v.tag !== 1 ? `tag=${v.tag}\n` : '')
            out += `resource=${v.resource}\ntown=${v.town}\nworkers=${v.workers}\ncondition=${v.condition}\n` + own(v, 'condition_')
        }
        for (const t of ai.targets) {
            out += '\n[target]\n' + (t.tag !== undefined && t.tag !== 2 ? `tag=${t.tag}\n` : '') + `target=${t.target}\n`
            if (t.creeps) out += `creeps=${t.creeps.join(', ')}\n`
            out += `condition=${t.condition}\n` + own(t, 'condition_')
        }
        for (const g of ai.groups) {
            out += `\n[group]\nindex=${g.index}\nname=${quote(g.name ?? '')}\n`
            for (const u of g.units) out += `unit=${u.id}, ${u.quantity}, ${u.max}, ${u.condition}\n` + own(u, 'unit_')
        }
        for (const p of ai.players) {
            out += `\n[player]\nindex=${p.index}\nteam=${p.team}\nrace=${p.race}\ncolor=${p.color}\nhandicap=${p.handicap}\nai=${p.ai}\ndifficulty=${p.difficulty}\nscript=${quote(p.script ?? '')}\n`
        }
        return out
    }

    // ---------------------------------------------------------------- page

    let model = null
    let file = ''
    let page = 'general'
    let names = {}
    const asked = new Set()

    /** The text again, after a change of the model. */
    function changed() {
        vscode.postMessage({type: 'edit', text: write(model)})
        render()
    }

    function el(tag, props = {}, ...children) {
        const e = Object.assign(document.createElement(tag), props)
        for (const c of children) if (c !== null && c !== undefined) e.append(c)
        return e
    }

    /** An id's input, its object's name beside it. */
    function idInput(value, set, {none = false} = {}) {
        const input = el('input', {className: 'id', value: value === 'none' ? '' : value, maxLength: 4, spellcheck: false, placeholder: none ? 'none' : ''})
        input.onchange = () => {
            const v = input.value.trim()
            set(v.length === 4 ? v : none && !v ? 'none' : value)
        }
        // The AI's heroes (`1HIA` ...): which one, its type's name.
        const hero = /^([123])HIA$/.exec(value)
        const heroId = hero && model.head.heroes?.[hero[1] - 1]
        const name = hero ? [`Hero ${hero[1]}${heroId && names[heroId] ? ` (${names[heroId][0]})` : ''}`] : names[value]
        return el('span', {className: 'idbox'}, input, el('span', {className: 'name', textContent: name ? name[0] : ''}))
    }

    function number(value, set, props = {}) {
        const input = el('input', {type: 'number', value: String(value), ...props})
        input.onchange = () => set(parseInt(input.value, 10) || 0)
        return input
    }

    function select(value, options, set) {
        const s = el('select')
        for (const [v, label] of options) s.append(el('option', {value: String(v), textContent: label, selected: v === value}))
        s.onchange = () => set(parseInt(s.value, 10))
        return s
    }

    function text(value, set, props = {}) {
        const input = el('input', {value, spellcheck: false, ...props})
        input.onchange = () => set(input.value)
        return input
    }

    const RACES = [[0, 'Custom'], [1, 'Human'], [2, 'Orc'], [3, 'Undead'], [4, 'Night Elf']]
    const OPTIONS = [
        [0x1, 'Melee'], [0x2, 'Target heroes'], [0x4, 'Repair structures'], [0x8, 'Heroes flee'], [0x10, 'Units flee'],
        [0x20, 'Groups flee'], [0x40, 'Have no mercy'], [0x80, 'Ignore injured'], [0x100, 'Heroes take items'],
        [0x200, 'Slow harvesting'], [0x400, 'Allow home changes'], [0x800, 'Smart artillery'], [0x1000, 'Remove injuries'],
        [0x2000, 'Set player name'], [0x4000, 'Random paths'], [0x8000, 'Defend users'], [0x10000, 'Heroes buy items'],
    ]
    const TOWNS = [[-1, 'Any town'], [0, 'Main town'], ...[1, 2, 3, 4, 5, 6, 7, 8, 9].map(n => [n, `Expansion ${n}`]), ...[0, 1, 2, 3, 4, 5, 6, 7, 8].map(k => [-3 - k, `Town with mine + ${k}`])]
    const TARGETS = [[0, 'Common allied target'], [1, 'New expansion location'], [2, 'Enemy major assault'], [3, 'Enemy expansion'], [4, 'Any enemy town'], [5, 'Creep camp'], [6, 'Purchase goblin zeppelin']]
    const WHAT = [[0, 'Unit'], [1, 'Upgrade'], [2, 'Expansion']]
    const ORDERS = ['1 2 3', '1 3 2', '2 1 3', '2 3 1', '3 1 2', '3 2 1']

    // ------------------------------------------------------- phrases

    // A test through the trigger editor's machinery (the server's
    // `ai::condition`): its phrase, a parameter's choices, an edit.
    const OP = {VIEW: 0, CHOICES: 1, EDIT: 2, CATALOG: 3}
    const SET_PARAM = 6
    const REPLACE = 9
    let nextAsk = 0
    const waiting = new Map()
    function ask(op, query) {
        const id = ++nextAsk
        vscode.postMessage({type: 'condition', id, op, query})
        return new Promise(resolve => waiting.set(id, resolve))
    }
    /** Each test's view, asked once. */
    const views = new Map()

    function spans(list, pick) {
        return list.map(s => {
            if (typeof s === 'string') return document.createTextNode(s)
            // A value typed in that's an object's id: its name, as World Editor shows it.
            const id = s.r === 'l' && s.s?.length === 1 && typeof s.s[0] === 'string' && s.s[0].length === 4 ? s.s[0] : null
            const inner = id && names[id] ? [document.createTextNode(names[id][0])] : spans(s.s ?? [], pick)
            const e = el('span', {className: `val r-${s.r}`, title: id ? `Change (${id})` : 'Change'}, ...inner)
            e.onclick = ev => {
                ev.stopPropagation()
                pick(s.p, e)
            }
            return e
        })
    }

    /** A list to pick from under `anchor`, filtered as typed; `typed` a value of its own when given. */
    function picker(anchor, title, entries, choose, typed) {
        document.querySelector('.picker')?.remove()
        const box = el('div', {className: 'picker'})
        const filter = el('input', {placeholder: 'Search', spellcheck: false})
        const items = el('div', {className: 'items'})
        const show = () => {
            const words = filter.value.toLowerCase().split(/\s+/).filter(Boolean)
            items.replaceChildren(...entries.filter(e => words.every(w => e.label.toLowerCase().includes(w))).slice(0, 300).map(e => {
                const row = el('div', {className: 'item', textContent: e.label})
                row.onclick = () => {
                    box.remove()
                    choose(e.arg)
                }
                return row
            }))
        }
        filter.oninput = show
        const close = el('button', {textContent: '×', title: 'Close'})
        close.onclick = () => box.remove()
        box.append(el('div', {className: 'picker-head'}, el('b', {textContent: title}), close), filter)
        if (typed) {
            const value = el('input', {value: typed.current ?? '', spellcheck: false})
            const ok = el('button', {textContent: 'Set'})
            ok.onclick = () => {
                box.remove()
                choose(typed.arg(value.value))
            }
            box.append(el('div', {className: 'typed'}, value, ok))
        }
        box.append(items)
        const r = anchor.getBoundingClientRect()
        box.style.left = `${r.left + window.scrollX}px`
        box.style.top = `${r.bottom + window.scrollY + 2}px`
        document.body.append(box)
        show()
        filter.focus()
    }

    /** `test` as its phrase; a change to it given to `set` as the test it makes. */
    function phrase(test, set) {
        const box = el('span', {className: 'phrase'})
        const edit = async (code, arg) => {
            const a = await ask(OP.EDIT, `${test}\n${code}\n${arg}`)
            if (a.test) set(a.test)
        }
        const fill = view => {
            const node = view.node
            const fn = el('button', {className: 'fn', textContent: 'ƒ', title: 'Another condition function'})
            fn.onclick = async () => {
                const list = await ask(OP.CATALOG, test)
                picker(fn, 'Condition', list.map(([name, title, category]) => ({label: `${category} - ${title}`, arg: name})), name => edit(REPLACE, name))
            }
            const raw = el('button', {className: 'fn', textContent: '✎', title: 'As text'})
            raw.onclick = () => box.replaceChildren(text(test, set, {className: 'test'}))
            const words = node ? spans(node.text, async (path, anchor) => {
                const c = await ask(OP.CHOICES, `${test}\n${path}`)
                if (c.error) return
                const entries = [
                    ...(c.presets ?? []).map(([key, name]) => ({label: name, arg: `${path}\npreset\n${key}`})),
                    ...(c.objects ?? []).map(([id, name]) => ({label: `${name} (${id})`, arg: `${path}\nvalue\n${id}`})),
                    ...(c.calls ?? []).map(([name, title, category]) => ({label: `${category ? category + ' - ' : ''}${title}`, arg: `${path}\ncall\n${name}`})),
                ]
                const current = c.current?.kind === 'value' ? c.current.value : ''
                picker(anchor, c.type_name ?? c.type ?? 'Value', entries, arg => edit(SET_PARAM, arg), c.value ? {current, arg: v => `${path}\nvalue\n${v}`} : null)
            }) : [document.createTextNode(test)]
            const errors = (view.errors ?? []).map(e => e[1]).join('; ')
            box.replaceChildren(fn, raw, el('span', {className: errors ? 'words bad' : 'words', title: errors}, ...words))
            // What's shown, for the tests.
            vscode.postMessage({type: 'phrase', test, words: box.querySelector('.words').textContent})
        }
        if (views.has(test)) fill(views.get(test))
        else {
            box.textContent = test
            ask(OP.VIEW, test).then(view => {
                views.set(test, view)
                fill(view)
            })
        }
        return box
    }

    /** A thing's condition: none, its own, or the list's; its own test after it. */
    function conditionCells(x) {
        const options = [[-1, 'None'], [-2, 'Its own'], ...model.conditions.map(c => [c.index, c.name])]
        const cells = [select(x.condition, options, v => {
            x.condition = v
            if (v === -2 && !x.test) x.test = 'OperatorCompareInteger(GetGold(), OperatorGreaterEq, "0")'
            changed()
        })]
        if (x.condition === -2) cells.push(phrase(x.test ?? '', v => {
            x.test = v
            changed()
        }))
        return cells
    }

    /** A list's rows with up, down and delete buttons, and an add button. */
    function table(items, head, row, make) {
        const t = el('table', {className: 'rows'})
        t.append(el('tr', {}, ...head.map(h => el('th', {textContent: h})), el('th')))
        items.forEach((x, i) => {
            const tools = el('td', {className: 'tools'})
            const button = (label, title, run) => {
                const b = el('button', {textContent: label, title})
                b.onclick = () => {
                    run()
                    changed()
                }
                tools.append(b)
            }
            button('↑', 'Up', () => i > 0 && items.splice(i - 1, 0, items.splice(i, 1)[0]))
            button('↓', 'Down', () => i < items.length - 1 && items.splice(i + 1, 0, items.splice(i, 1)[0]))
            button('×', 'Delete', () => items.splice(i, 1))
            t.append(el('tr', {}, ...row(x, i).map(c => el('td', {}, c)), tools))
        })
        const add = el('button', {className: 'add', textContent: '+ Add'})
        add.onclick = () => {
            items.push(make())
            changed()
        }
        return el('div', {}, t, add)
    }

    function general() {
        const h = model.head
        const options = el('div', {className: 'options'}, ...OPTIONS.map(([bit, label]) => {
            const box = el('input', {type: 'checkbox', checked: (h.options & bit) !== 0})
            box.onchange = () => {
                h.options = box.checked ? h.options | bit : h.options & ~bit
                changed()
            }
            return el('label', {}, box, ' ' + label)
        }))
        const worker = (i, label) => el('div', {className: 'field'}, el('span', {textContent: label}), idInput(h.workers[i] ?? 'none', v => {
            h.workers[i] = v
            changed()
        }))
        return el('div', {},
            el('div', {className: 'field'}, el('span', {textContent: 'Name'}), text(h.name ?? '', v => {
                h.name = v
                changed()
            })),
            el('div', {className: 'field'}, el('span', {textContent: 'Race'}), select(h.race, RACES, v => {
                h.race = v
                changed()
            })),
            worker(0, 'Gold worker'), worker(1, 'Lumber worker'), worker(2, 'Base building'), worker(3, 'Mine building'),
            el('h3', {textContent: 'Options'}), options)
    }

    function heroes() {
        const h = model.head
        const out = el('div', {})
        h.heroes.forEach((hero, i) => out.append(el('div', {className: 'field'}, el('span', {textContent: `Hero ${i + 1}`}), idInput(hero, v => {
            h.heroes[i] = v
            changed()
        }, {none: true}))))
        out.append(el('h3', {textContent: 'Chances of each order (percent)'}))
        out.append(el('div', {className: 'orders'}, ...h.hero_orders.map((p, i) => el('label', {}, `${ORDERS[i]} `, number(p, v => {
            h.hero_orders[i] = v
            changed()
        }, {min: 0, max: 100})))))
        out.append(el('h3', {textContent: 'Skills, level 1 to 10'}))
        h.heroes.forEach((hero, i) => {
            if (hero === 'none') return
            for (let o = 0; o < 3; o++) {
                const skills = h.skills[i * 3 + o]
                if (!skills) continue
                out.append(el('div', {className: 'skills'}, el('span', {textContent: `${names[hero]?.[0] ?? hero} as hero ${o + 1}`}),
                    ...skills.map((s, l) => {
                        const input = el('input', {className: 'id', value: s === 'none' ? '' : s, maxLength: 4, title: `Level ${l + 1}${names[s] ? ': ' + names[s][0] : ''}`})
                        input.onchange = () => {
                            skills[l] = input.value.trim().length === 4 ? input.value.trim() : 'none'
                            changed()
                        }
                        return input
                    })))
            }
        })
        return out
    }

    function conditions() {
        return table(model.conditions, ['Name', 'Test'], c => [
            text(c.name ?? '', v => {
                c.name = v
                changed()
            }),
            phrase(c.test ?? '', v => {
                c.test = v
                changed()
            }),
        ], () => ({index: Math.max(-1, ...model.conditions.map(c => c.index)) + 1, name: 'New condition', test: 'OperatorCompareInteger(GetGold(), OperatorGreaterEq, "0")'}))
    }

    function building() {
        return table(model.build, ['What', 'Type', 'Town', 'Condition'], b => [
            select(b.what ?? 0, WHAT, v => {
                b.what = v
                if (v === 2) b.id = 'XEIA'
                changed()
            }),
            b.what === 2 ? el('span', {className: 'name', textContent: 'an expansion'}) : idInput(b.id, v => {
                b.id = v
                changed()
            }),
            select(b.town, TOWNS, v => {
                b.town = v
                changed()
            }),
            el('span', {}, ...conditionCells(b)),
        ], () => ({what: 0, id: model.head.workers[0] ?? 'hpea', town: -1, condition: -1}))
    }

    function harvesting() {
        const workers = [[-1, 'All'], [-2, 'All not attacking'], ...Array.from({length: 91}, (_, n) => [n, String(n)])]
        return table(model.harvest, ['Resource', 'Town', 'Workers', 'Condition'], v => [
            select(v.resource, [[0, 'Gold'], [1, 'Lumber']], x => {
                v.resource = x
                changed()
            }),
            select(v.town, TOWNS, x => {
                v.town = x
                changed()
            }),
            select(v.workers, workers, x => {
                v.workers = x
                changed()
            }),
            el('span', {}, ...conditionCells(v)),
        ], () => ({resource: 0, town: -3, workers: 5, condition: -1}))
    }

    function targets() {
        return table(model.targets, ['Target', 'Creeps', 'Condition'], t => [
            select(t.target, TARGETS, v => {
                t.target = v
                t.creeps = v === 5 ? t.creeps ?? [0, 100, 0] : undefined
                changed()
            }),
            t.target === 5 ? el('span', {},
                number(t.creeps[0], v => {
                    t.creeps[0] = v
                    changed()
                }, {title: 'Least strength'}),
                number(t.creeps[1], v => {
                    t.creeps[1] = v
                    changed()
                }, {title: 'Most strength'}),
                (() => {
                    const box = el('input', {type: 'checkbox', checked: t.creeps[2] !== 0, title: 'Flyers'})
                    box.onchange = () => {
                        t.creeps[2] = box.checked ? 1 : 0
                        changed()
                    }
                    return el('label', {}, box, ' flyers')
                })()) : el('span'),
            el('span', {}, ...conditionCells(t)),
        ], () => ({target: 0, condition: -1}))
    }

    function attacking() {
        const h = model.head
        const groups = model.groups.map(g => [g.index, g.name])
        const out = el('div', {},
            el('div', {className: 'field'}, el('span', {textContent: 'Minimum forces'}), select(h.minimum_forces, groups, v => {
                h.minimum_forces = v
                changed()
            })),
            el('div', {className: 'field'}, el('span', {textContent: 'Initial delay (seconds)'}), number(h.initial_delay, v => {
                h.initial_delay = v
                changed()
            }, {min: 0})),
            (() => {
                const box = el('input', {type: 'checkbox', checked: h.repeat_waves !== 0})
                box.onchange = () => {
                    h.repeat_waves = box.checked ? 1 : 0
                    changed()
                }
                return el('label', {className: 'field'}, box, ' Repeat waves')
            })(),
            el('h3', {textContent: 'Attack waves'}),
            table(h.waves, ['Group', 'Delay (seconds)'], w => [
                select(w[0], groups, v => {
                    w[0] = v
                    changed()
                }),
                number(w[1], v => {
                    w[1] = v
                    changed()
                }, {min: 0}),
            ], () => [model.groups[0]?.index ?? 0, 0]))
        out.append(el('h3', {textContent: 'Attack groups'}))
        const quantities = [[-1, 'All'], ...Array.from({length: 91}, (_, n) => [n, String(n)])]
        for (const g of model.groups) {
            const box = el('div', {className: 'group'}, text(g.name ?? '', v => {
                g.name = v
                changed()
            }, {className: 'group-name'}))
            box.append(table(g.units, ['Unit', 'Quantity', 'Most', 'Condition'], u => [
                idInput(u.id, v => {
                    u.id = v
                    changed()
                }),
                select(u.quantity, quantities, v => {
                    u.quantity = v
                    changed()
                }),
                select(u.max, quantities, v => {
                    u.max = v
                    changed()
                }),
                el('span', {}, ...conditionCells(u)),
            ], () => ({id: '1HIA', quantity: 1, max: 1, condition: -1})))
            out.append(box)
        }
        const add = el('button', {className: 'add', textContent: '+ Add group'})
        add.onclick = () => {
            model.groups.push({index: Math.max(-1, ...model.groups.map(g => g.index)) + 1, name: 'New group', units: []})
            changed()
        }
        out.append(add)
        return out
    }

    const PAGES = [['general', 'General', general], ['heroes', 'Heroes', heroes], ['conditions', 'Conditions', conditions], ['building', 'Building', building], ['harvesting', 'Harvesting', harvesting], ['targets', 'Targets', targets], ['attacking', 'Attacking', attacking]]

    /** Every id the model has, for their names. */
    function ids() {
        const h = model.head
        // The tests' four-character strings may be objects' ids too.
        const tests = [model.conditions, model.build, model.harvest, model.targets, model.groups.flatMap(g => g.units)].flat().map(x => x.test ?? '').join(' ')
        const quoted = [...tests.matchAll(/"([^"\\]{4})"/g)].map(m => m[1])
        const all = [...(h.workers ?? []), ...(h.heroes ?? []), ...h.skills.flat(), ...model.build.map(b => b.id), ...model.groups.flatMap(g => g.units.map(u => u.id)), ...quoted]
        return [...new Set(all)].filter(i => i && i.length === 4 && i !== 'none' && !asked.has(i))
    }

    function render() {
        if (!model) return
        const wanted = ids()
        if (wanted.length) {
            wanted.forEach(i => asked.add(i))
            vscode.postMessage({type: 'names', ids: wanted})
        }
        const tabs = el('div', {className: 'tabs'}, ...PAGES.map(([key, label]) => {
            const b = el('button', {textContent: label, className: key === page ? 'on' : ''})
            b.onclick = () => {
                page = key
                vscode.postMessage({type: 'shown', page})
                render()
            }
            return b
        }))
        const asText = el('button', {textContent: 'Open as Text'})
        asText.onclick = () => vscode.postMessage({type: 'openText'})
        const exported = el('button', {textContent: 'Export AI Script', title: 'The .ai World Editor exports of it'})
        exported.onclick = () => vscode.postMessage({type: 'export'})
        const body = PAGES.find(p => p[0] === page)[2]()
        const scroll = document.scrollingElement.scrollTop
        root.replaceChildren(el('div', {className: 'top'}, el('h2', {textContent: `${model.head.name || file}`}), tabs, el('div', {className: 'top-buttons'}, exported, asText)), el('div', {className: 'page'}, body))
        document.scrollingElement.scrollTop = scroll
        // What's shown, for the tests.
        vscode.postMessage({type: 'rendered', page, name: model.head.name, rows: root.querySelectorAll('table.rows tr').length, named: root.querySelectorAll('.name:not(:empty)').length})
    }

    window.addEventListener('message', e => {
        const msg = e.data
        if (msg.type === 'text') {
            file = msg.file
            model = parse(msg.text)
            render()
        } else if (msg.type === 'names') {
            Object.assign(names, msg.names)
            // The phrases again, with the names.
            views.clear()
            render()
        } else if (msg.type === 'page') {
            page = msg.page
            render()
        } else if (msg.type === 'condition') {
            waiting.get(msg.id)?.(msg.answer)
            waiting.delete(msg.id)
        } else if (msg.type === 'setParam' && model) {
            // For the tests: condition `index`'s parameter at `path` set.
            const c = model.conditions[msg.index]
            ask(OP.EDIT, `${c.test}\n${SET_PARAM}\n${msg.path}\n${msg.kind}\n${msg.value}`).then(a => {
                if (a.test) {
                    c.test = a.test
                    changed()
                }
            })
        } else if (msg.type === 'setName' && model) {
            // For the tests: the name typed.
            model.head.name = msg.name
            changed()
        }
    })
    vscode.postMessage({type: 'ready'})
})()
