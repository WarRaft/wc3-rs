'use strict'

/**
 * A model's preview for WarRaft (website-rs previews.rs), in parts that
 * the command (warraft.js `makePreviews`: the site's queue here) and the
 * bridge (`preview`: the MCP server's `warraft_previews`) both use:
 *
 * - `fetchModel`: a user's model the site hands out downloaded with its
 *   textures (each where the model names it; the game's: the drawer's
 *   game's) into a folder of its own;
 * - `drawPreview`: one drawn in a viewer of the previews' host (model-
 *   viewer.js `previewHost`: out of sight), its `Stand` round as an
 *   animated WebP of `SIZE` px square and one of its frames as a still
 *   (the first; a spell's effect, with little in it yet: its fullest);
 * - `filesOf`: of what was drawn, the still and the animation (none for
 *   a model that doesn't move).
 */

const fs = require('fs')
const path = require('path')
const {commands} = require('vscode')
const {send} = require('./site-request')

/** From where a model is seen, degrees round it from its front (the viewer's own). */
const YAW = 0.5 * 180 / Math.PI
/** A preview's side, px. */
const SIZE = 256
/**
 * How well they're drawn: the site keeps a preview's with it, and one made
 * by a lower number is made again by itself (website-rs previews.rs
 * `start`). One more when previews come out better for it, of portraits or
 * of all other models: every one of those on the site is then redrawn.
 * Portraits: 2, each through its own camera (2026-12-31). Models: 2, a
 * spell's effect stilled where most of it is seen and all of it in the
 * square (2026-12-31). `blank`: one more when only what came out empty is
 * found: those alone are redrawn. 2: another animation when `Stand` has
 * nothing in it, a tiny model from near (2027-01-01). `dress`: 2, the
 * game's models in the textures the site says (`dressed`): those usually
 * worn otherwise than their files say are redrawn (2027-01-01).
 */
const DRAWER = {model: 2, portrait: 2, blank: 2, dress: 2}
/** The longest a model is waited for. */
const READ_MAX = 60000

/**
 * The model `m` (the site's claim: `{key, model, textures: [{path, key,
 * game}]}`; a recolour of a model the same, by a key of its own) of the
 * site `site` in `dir/<key>/`: its file. `said`: told how the requests go
 * (site-request.js).
 */
async function fetchModel(site, m, dir, said) {
    const bytes = async url => {
        const r = await send({method: 'GET', url: String(new URL(url, site)), headers: {'Accept-Encoding': 'identity'}, said})
        if (r.status !== 200) throw new Error(`${url}: ${r.status}`)
        return r.body
    }
    const at = path.join(dir, m.key)
    fs.mkdirSync(at, {recursive: true})
    const file = path.join(at, `${m.key}.mdx`)
    fs.writeFileSync(file, await bytes(m.model))
    for (const x of m.textures ?? []) {
        if (x.game) continue
        // A name is the site's word: never a path out of the folder.
        const parts = path.win32.normalize(x.path).split('\\').filter(p => p && p !== '..' && !p.includes(':'))
        if (!parts.length) continue
        const to = path.join(at, ...parts)
        fs.mkdirSync(path.dirname(to), {recursive: true})
        fs.writeFileSync(to, await bytes(`/api/assets/${x.key}`))
    }
    return file
}

/**
 * A model's text (MDL) with the textures of `dress` (the site's: `[{slot,
 * path}]`) in it: `3` its fourth texture's, `r31` in place of its
 * replaceable one 31.
 */
function dressed(text, dress) {
    const to = new Map(dress.map(d => [String(d.slot), String(d.path).replace(/["\r\n]/g, '')]))
    return text.replace(/^Textures \d+ \{[^]*?^\}/m, all => {
        let i = -1
        return all.replace(/^\tBitmap \{[^]*?^\t\}/gm, one => {
            i++
            const id = /^\s*ReplaceableId (\d+),/m.exec(one)?.[1]
            const path = id ? to.get(`r${id}`) : to.get(String(i))
            if (path === undefined) return one
            return one.replace(/^(\s*Image )"[^"]*"/m, (_, at) => `${at}"${path}"`).replace(/^\s*ReplaceableId \d+,\r?\n/m, '')
        })
    })
}

/**
 * The model drawn in `host`: `{root, gamepath}` the game's of the project
 * at `root` (`dress`: in these textures of the game's, `dressed`), `{file}`
 * one on disk (`called`: its name, when the file's isn't it; `root`: the
 * game's textures it names are that project's). Of the project its game
 * alone: nothing of its map's, whatever it puts in place of the game's.
 * A portrait (`X_Portrait`, or one of portraits' animations only) is seen
 * through its own camera. Its frames in `to`, named `name`:
 * `turn` (the site's): from where it's seen, degrees round it from its
 * front (none: a little to its left of it).
 * `wc3.model.frames`' answer (`{ok, files, moving, frames}` or `{ok:
 * false, error}`; `late`: not in time, nothing said of the model).
 */
async function drawPreview(host, model, {to, name}) {
    const portrait = /_portrait(\.\w+)?$/i.test(model.gamepath ?? model.called ?? path.basename(model.file))
    const view = model.gamepath ? await host.open(model.root, model.gamepath, model.dress) : await host.openFile(model.file, model.root)
    try {
        // Drawn once its model is read (a busy machine: not at once).
        const till = Date.now() + READ_MAX
        while (!view.info && Date.now() < till) await new Promise(r => setTimeout(r, 100))
        if (!view.info) return {ok: false, late: true, error: `not read in ${READ_MAX / 1000} s`}
        if (view.info.error) return {ok: false, error: view.info.error}
        // (Its page draws it a moment after.)
        for (let i = 0; i < 20; i++) {
            await new Promise(r => setTimeout(r, 500))
            const r = await commands.executeCommand('wc3.model.frames', {
                uri: view.document.uri.toString(), square: SIZE, portrait, still: true, to, name,
                // Farther than the fit: the square found in the view (all of it in it).
                camera: {zoom: 0.8, ...!portrait && model.turn ? {yaw: YAW + model.turn} : {}},
                show: {grid: false, bones: false, attachments: false, collisions: false, events: false, sounds: false},
                // (Its whole round in 45 frames at most: a long one fewer a second.)
                frames: {format: 'webp', fps: 15, max: 45, quality: 0.8, angles: 1, transparent: true},
            })
            if (r?.ok) return r
            if (r && r.error !== 'nothing drawn') return r
        }
        return {ok: false, error: 'read, but nothing in it to draw'}
    } finally {
        host.close(view)
    }
}

/** Of what was drawn: `{still, animation}` (nothing moving: no animation). */
function filesOf(r) {
    const still = r.files.find(f => f.endsWith('_still.webp'))
    return {still, animation: r.moving ? r.files.find(f => !f.endsWith('_still.webp')) ?? null : null}
}

module.exports = {SIZE, DRAWER, dressed, fetchModel, drawPreview, filesOf}
