'use strict'

/**
 * What an AI agent does by the MCP server's tools, by hand: commands that
 * run the same tools (`wc3 tool <name>`, their arguments and answer JSON),
 * so both do the same.
 *
 * - **Take Code out of Triggers…** (`wc3.wct.takeOut`, a map's Explorer
 *   menu; `wct_extract`): the code of a map's custom text triggers and its
 *   custom script into the project's code, the map staying a `.w3x`; which
 *   ones is picked.
 * - **Run a Scenario in the Game** (`wc3.game.play`; `game_play`): the
 *   steps of a `.scenario` file (`5s click 0.5 0.4`, `6s shot`) played in
 *   the game out of sight, its pictures on a page after. Elsewhere than in
 *   such a file: a new one with an example.
 * - **Run the Map's Script without the Game…** (`wc3.jass.state`;
 *   `project_build`, then `jass_state` of the map built): the state its
 *   `config` and `main` leave, a JSON document.
 * - **Set Up AI Agents for Every Folder** (`wc3.mcp.everywhere`; `wc3
 *   install --user`): Claude Code has the server where there's no project
 *   yet, to make one.
 */

const fs = require('fs')
const path = require('path')
const {commands, env, languages, window, workspace, CodeLens, EventEmitter, ProgressLocation, Range, Uri} = require('vscode')
const edit = require('./manifest-edit')
const {fileFor, manifestOf, runWc3, saveFiles, settingsText, writeSettings} = require('./project')
const {TEXT_FORM, pathOf} = require('./uris')

const SCENARIO = 'wc3-scenario'

const EXAMPLE = `// A scenario: the map built and played out of sight, its pictures shown after.
// A step a line, its time from the map's first picture. Places are parts of
// the picture from its top left, 0 to 1.
//
//   shot [name]          a picture
//   click x y            also rclick, dclick, move
//   drag x0 y0 x1 y1     a frame drawn around units
//   wheel x y notches
//   key F10              a letter, a digit, F1 ... F12, Esc, Enter, Space, Tab, arrows
//   chord Ctrl 1         keys held together
//   type text            after key Enter: the chat
//   state                the last step: what the map's script has made, in a file

3s shot start
4s click 0.5 0.45
5s shot clicked
`

/**
 * @param {import('vscode').ExtensionContext} context
 * @param {string} binary
 * @param {(arg: any, title: string) => Promise<string | null>} pickManifest
 */
function registerAgentTools(context, binary, pickManifest) {
    /** The tool `name`'s answer, or an error of what it said. */
    const tool = async (name, args) => {
        const {code, out, err} = await runWc3(binary, ['tool', name], {input: JSON.stringify(args)})
        if (code) throw new Error(err.trim().replace(/^error: /, '') || `wc3 tool ${name}: ${code}`)
        return JSON.parse(out)
    }
    const busy = (title, what) => window.withProgress({location: ProgressLocation.Notification, title: `WC3: ${title}`}, what)

    /**
     * @param {Uri} [uri] the map
     * @param {{triggers?: string[], custom?: boolean}} [given] instead of asking: the tests
     */
    const takeOut = async (uri, given) => {
        let map = uri instanceof Uri ? pathOf(uri) : undefined
        if (!map) map = (await window.showOpenDialog({canSelectMany: false, filters: {'Warcraft III map': ['w3x', 'w3m']}, title: 'The code of which map\'s triggers?'}))?.[0]?.fsPath
        if (!map) return null
        const manifest = manifestOf(map)
        if (!manifest) {
            const go = await window.showInformationMessage(`${path.basename(map)} is in no project: its code goes into a project's files.`, 'New Project from Map…')
            if (go) await commands.executeCommand('wc3.project.fromMap', Uri.file(map))
            return null
        }
        const root = path.dirname(manifest)
        // The project's own code folder: the first it names, else `src`.
        const raws = edit.get(settingsText(manifest), 'code', 'sources')
        const base = raws.map(edit.unvalue).map(f => f.replace(/[\\/]?[^\\/]*[*?[].*$/, '')).find(f => f && !/\.[a-z]+$/i.test(f))
        const into = path.resolve(root, base ?? 'src')
        const plan = await tool('wct_extract', {archive: map, into, dry_run: true})
        const custom = plan.files.includes('_custom.j')
        let picked = given
        if (!picked) {
            const items = [
                ...(custom ? [{label: 'The map\'s custom script', description: '_custom.j', picked: true, custom: true}] : []),
                ...plan.triggers.map(t => ({label: t, description: `${t.replace(/[^A-Za-z0-9_]/g, '_')}.j`, picked: true})),
                ...plan.off.map(t => ({label: t, description: 'off: World Editor leaves its code out'})),
            ]
            const list = await window.showQuickPick(items, {canPickMany: true, title: `Code of ${path.basename(map)} into ${path.relative(root, into) || '.'}/ (the map is kept in .backup/)`, placeHolder: 'These go off the map into files; GUI triggers stay on it'})
            if (!list?.length) return null
            picked = {custom: list.some(i => i.custom), triggers: list.filter(i => !i.custom).map(i => i.label)}
        }
        // (The settings first: the files are the project's code as they come.)
        if (!base) {
            const file = fileFor(manifest, 'code')
            await writeSettings(file, edit.set(fs.readFileSync(file, 'utf8'), 'code', 'sources', [...raws, edit.value('src')]))
        }
        const done = await tool('wct_extract', {archive: map, into, triggers: picked.triggers ?? plan.triggers, custom: picked.custom ?? custom})
        await commands.executeCommand('revealInExplorer', Uri.file(path.join(into, done.files[0]))).then(undefined, () => {})
        const notes = done.notes.length ? ` Look at: ${done.notes.join('; ')}.` : ''
        window.showInformationMessage(`WC3: ${done.files.length} files in ${path.relative(root, into) || '.'}/, their triggers off ${path.basename(map)} (as it was: ${path.basename(done.backup ?? '')}).${notes}`)
        return done
    }

    let playing = false
    /** @param {Uri} [uri] the scenario */
    const play = async uri => {
        const at = uri instanceof Uri ? uri : window.activeTextEditor?.document.uri
        const open = workspace.textDocuments.find(d => d.uri.toString() === at?.toString())
        const doc = at && (open?.languageId === SCENARIO || /\.scenario$/i.test(at.path)) ? open ?? await workspace.openTextDocument(at) : null
        if (!doc) {
            await window.showTextDocument(await workspace.openTextDocument({language: SCENARIO, content: EXAMPLE}))
            return null
        }
        if (playing) return window.showWarningMessage('WC3: a scenario is being played.'), null
        const manifest = await pickManifest(doc.isUntitled ? undefined : doc.uri, 'Play the map of which project?')
        if (!manifest) return window.showWarningMessage('WC3: no wc3.bni in the workspace or above the scenario.'), null
        const root = path.dirname(manifest)
        await saveFiles(root)
        // (`.wc3/` is out of version control.)
        const into = path.join(root, '.wc3', 'play')
        playing = true
        try {
            const r = await busy(`playing the map of ${path.basename(root)}…`, () => tool('game_play', {path: root, steps: doc.getText(), into}))
            const link = f => encodeURI(path.basename(f))
            const page = [
                `# ${doc.isUntitled ? 'A scenario' : path.basename(pathOf(doc.uri))}`,
                ...r.shots.map(s => `**${s.step}**\n\n![${s.step}](${link(s.file)})`),
                ...(r.not_done ? [`Not done: ${r.not_done.join('; ')}`] : []),
                ...(r.state ? [`The script's state: [${path.basename(r.state)}](${link(r.state)})`] : []),
                ...(r.problems.length ? ['Problems the game\'s log has:\n\n```\n' + r.problems.join('\n') + '\n```'] : []),
                `[The game's log](${link(r.log)})`,
            ]
            const file = path.join(into, 'result.md')
            fs.writeFileSync(file, page.join('\n\n') + '\n')
            await commands.executeCommand('markdown.showPreviewToSide', Uri.file(file))
            return r
        } finally {
            playing = false
        }
    }

    /** @param {Uri} [arg] @param {{seconds?: number}} [given] */
    const state = async (arg, given) => {
        const manifest = await pickManifest(arg, 'The script of which project\'s map?')
        if (!manifest) return window.showWarningMessage('WC3: no wc3.bni in the workspace or above the active file.'), null
        const asked = given ? String(given.seconds ?? 0) : await window.showInputBox({title: 'The map\'s script run on our VM, with no game', prompt: 'Seconds of the game after main (its timers fire)', value: '0', validateInput: v => /^\d+(\.\d+)?$/.test(v) ? null : 'A number of seconds'})
        if (asked === undefined) return null
        await saveFiles(path.dirname(manifest))
        const r = await busy('running the map\'s script…', async () => {
            const built = await tool('project_build', {path: path.dirname(manifest)})
            if (built.errors?.length) throw new Error(`the build: ${built.errors.slice(0, 5).join('; ')}`)
            return tool('jass_state', {path: built.script || 'war3map.j', archive: built.out, project: path.dirname(manifest), seconds: Number(asked), limit: 1000})
        })
        await window.showTextDocument(await workspace.openTextDocument({language: 'json', content: JSON.stringify(r, null, 2)}))
        return r
    }

    /**
     * The binaries of `arg` (a file, a folder, a project's wc3.bni) kept as
     * their text, or back.
     * @param {'text' | 'binary'} to
     * @param {Uri} [arg]
     * @param {{replace?: boolean}} [given] instead of asking: the tests
     */
    const convert = async (to, arg, given) => {
        const at = arg instanceof Uri ? pathOf(arg) : await pickManifest(undefined, `Convert the map of which project to ${to}?`)
        if (!at) return window.showWarningMessage('WC3: no wc3.bni in the workspace or above the active file.'), null
        // What's typed and not saved is lost with the file: saved first.
        const under = d => d.uri.scheme !== 'untitled' && (pathOf(d.uri) === at || pathOf(d.uri).startsWith((/\.bni$/i.test(at) && !TEXT_FORM.test(at) ? path.dirname(at) : at) + path.sep))
        for (const d of workspace.textDocuments.filter(d => d.isDirty && under(d))) if (!await d.save()) throw new Error(`${path.basename(pathOf(d.uri))} isn't saved`)
        const r = await busy(`converting to ${to}…`, () => tool('map_text', {path: at, to}))
        const both = r.files.filter(f => f.both)
        if (both.length) {
            const names = both.map(f => path.basename(f.from)).join(', ')
            const go = given ? given.replace && 'Replace' : await window.showWarningMessage(
                `${names}: both forms are there. Keep ${both.length > 1 ? 'these' : 'this one'}?`,
                {modal: true, detail: `${both.map(f => path.basename(f.to)).join(', ')} is made anew of ${both.length > 1 ? 'them' : 'it'}, and what it has now is lost.`},
                'Replace',
            )
            if (go === 'Replace') {
                for (const f of both) {
                    const again = await tool('map_text', {path: f.from, to, replace: true})
                    r.converted += again.converted
                    r.files.splice(r.files.indexOf(f), 1, ...again.files)
                }
            }
        }
        const gone = new Set(r.files.filter(f => !f.error).map(f => f.from))
        for (const tab of window.tabGroups.all.flatMap(g => g.tabs)) if (tab.input?.uri && gone.has(pathOf(tab.input.uri))) await window.tabGroups.close(tab)
        const errors = r.files.filter(f => f.error && !f.both).map(f => f.error)
        if (errors.length) window.showErrorMessage(`WC3: kept as they were: ${errors.join('; ')}`)
        if (r.converted) window.showInformationMessage(`WC3: ${r.converted} file${r.converted > 1 ? 's' : ''} kept as ${to === 'text' ? 'text' : 'the game\'s'}.`)
        else if (!r.files.length) window.showInformationMessage(`WC3: nothing to convert to ${to} there.`)
        return r
    }

    const everywhere = async () => {
        const {code, out, err} = await runWc3(binary, ['install', '--user'])
        if (code) throw new Error(err.trim())
        const {user} = JSON.parse(out)
        const hand = /^by hand: (.*)$/s.exec(user)?.[1]
        if (hand) {
            const go = await window.showInformationMessage('WC3: Claude Code isn\'t found here. For it, or another agent, run this command once in a terminal.', {modal: true, detail: hand}, 'Copy')
            if (go) await env.clipboard.writeText(hand)
        } else {
            window.showInformationMessage(user === 'kept' ? 'WC3: Claude Code has the server wc3 already.' : 'WC3: Claude Code has the server wc3 in every folder now, from its next session.')
        }
        return user
    }

    const lenses = new EventEmitter()
    const command = (name, run) => commands.registerCommand(name, (...a) => run(...a).catch(e => { window.showErrorMessage(`WC3: ${e.message}`) }))
    context.subscriptions.push(
        lenses,
        command('wc3.wct.takeOut', takeOut),
        command('wc3.game.play', play),
        command('wc3.jass.state', state),
        command('wc3.map.toText', (uri, _, given) => convert('text', uri, given)),
        command('wc3.map.toBinary', (uri, _, given) => convert('binary', uri, given)),
        command('wc3.mcp.everywhere', everywhere),
        languages.registerCodeLensProvider({language: SCENARIO}, {
            provideCodeLenses: doc => [new CodeLens(new Range(0, 0, 0, 0), {title: '$(play) Run in the Game', command: 'wc3.game.play', arguments: [doc.uri], tooltip: 'The map built and played out of sight, its pictures shown after'})],
        }),
    )
    return {tool}
}

module.exports = {registerAgentTools}
