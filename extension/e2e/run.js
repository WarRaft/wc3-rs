#!/usr/bin/env node
/**
 * Runs the tests in the editor (`suite.js`) in a VS Code of its own: the
 * one installed (`VSCODE`, else /Applications's), a profile and
 * extensions folder of its own (no other extension), this extension
 * from its folder, on a copy of a map in a folder of its own with a
 * `wc3.bni` naming the game (`WC3_GAME`; `E2E_HD=1`: its HD, a
 * Reforged install's; `E2E_LOCALE`: its locale, `enUS` for the names
 * the steps look for).
 *
 *   node e2e/run.js [map.w3x] [all | current | step,step...]
 *
 * Without a map: Diablo III beta's as its project beside this one builds
 * it (`../../DiabloIII/build/map.w3x`).
 *
 * Which steps (`suite.js`'s `STEPS`): all of them (`npm run e2e`), the
 * work in hand's (`current`, its `CURRENT`: `npm run e2e:current`), or
 * those named; a step's needs and the World Editor opened with them.
 *
 * What the tests say goes to `<out>/log.txt`, printed when it's done;
 * screenshots to `<out>/*.png`, this VS Code's window alone (macOS
 * `screencapture -l`: the terminal needs Screen Recording). `E2E_OUT` is `<out>`, a fresh temporary folder
 * without it. Exits as the tests did.
 */
const {spawn, execFile} = require('child_process')
const fs = require('fs')
const os = require('os')
const path = require('path')

const ext = path.resolve(__dirname, '..')
// A map (a path with an extension), and which steps.
const given = process.argv.slice(2)
const mapArg = given.find(a => /\.w3[xm]$/i.test(a))
const which = given.find(a => a !== mapArg) || 'all'
const diablo = path.join(ext, '..', '..', 'DiabloIII')
const map = path.resolve(mapArg || path.join(diablo, 'build', 'map.w3x'))
if (!fs.existsSync(map)) {
    console.error(`no map ${map}${mapArg ? '' : ` (build it: wc3 build --project ${diablo})`}`)
    process.exit(2)
}
const game = process.env.WC3_GAME || '/Volumes/TrascendSSD/Warcraft III (Vanilla)/Warcraft III 1.26a Full (EN)'
const code = process.env.VSCODE || '/Applications/Visual Studio Code.app/Contents/MacOS/Code'
const out = process.env.E2E_OUT || fs.mkdtempSync(path.join(os.tmpdir(), 'wc3-e2e-'))

fs.rmSync(path.join(out, 'workspace'), {recursive: true, force: true})
const workspace = path.join(out, 'workspace')
fs.mkdirSync(workspace, {recursive: true})
fs.copyFileSync(map, path.join(workspace, 'map.w3x'))
fs.writeFileSync(path.join(workspace, 'wc3.bni'), `[project]\ngame=${JSON.stringify(game)}\n${process.env.E2E_HD || process.env.E2E_DE || process.env.E2E_LOCALE ? '\n[reforged]\n' : ''}${process.env.E2E_HD ? 'hd=1\n' : ''}${process.env.E2E_DE ? 'de=1\n' : ''}${process.env.E2E_LOCALE ? `locale=${process.env.E2E_LOCALE}\n` : ''}\n[map]\nroot=map.w3x\n\n[build]\n\n[build]\nname=release\nuglify=1\n`)
fs.rmSync(path.join(out, 'log.txt'), {force: true})
// A trigger of custom text taken out with its code.
fs.mkdirSync(path.join(workspace, 'triggers'), {recursive: true})
fs.writeFileSync(path.join(workspace, 'triggers', 'Setup.trg'), '[trigger]\nname="Setup"\ndescription=""\ncustom_text=1\n')
fs.writeFileSync(path.join(workspace, 'triggers', 'Setup.j'), 'function InitTrig_Setup takes nothing returns nothing\nendfunction\n')

// The profile's socket path must be short (macOS: 103 characters).
const profile = fs.mkdtempSync(path.join(os.tmpdir(), 'wc3e2e-'))
// A window filling the screen, with nothing but the editor in it.
fs.mkdirSync(path.join(profile, 'u', 'User'), {recursive: true})
fs.writeFileSync(path.join(profile, 'u', 'User', 'settings.json'), JSON.stringify({
    'window.newWindowDimensions': 'maximized',
    // E2E_ZOOM: the window's zoom (the marketplace's pictures: 2, its text readable when made smaller).
    'window.zoomLevel': Number(process.env.E2E_ZOOM || 0),
    'window.restoreWindows': 'none',
    'workbench.startupEditor': 'none',
    'workbench.secondarySideBar.defaultVisibility': 'hidden',
    'workbench.tips.enabled': false,
    'chat.disableAIFeatures': true,
    'extensions.ignoreRecommendations': true,
    'security.workspace.trust.enabled': false,
}, null, 2))
// A theme extension of the tests': a `.tmTheme` theme and a JSON one
// whose rules are a `.tmTheme`'s, neither asking for semantic colors.
const themes = path.join(profile, 'themes')
fs.mkdirSync(themes, {recursive: true})
fs.writeFileSync(path.join(themes, 'package.json'), JSON.stringify({
    name: 'wc3-e2e-themes', publisher: 'e2e', version: '0.0.1', engines: {vscode: '*'},
    contributes: {themes: [
        {label: 'E2E Plist', uiTheme: 'vs-dark', path: './plist.tmTheme'},
        {label: 'E2E Json', uiTheme: 'vs-dark', path: './json-color-theme.json'},
    ]},
}))
const rule = (scope, color) => `<dict><key>scope</key><string>${scope}</string><key>settings</key><dict><key>foreground</key><string>${color}</string></dict></dict>`
fs.writeFileSync(path.join(themes, 'plist.tmTheme'), `<?xml version="1.0" encoding="UTF-8"?>\n<plist version="1.0"><dict><key>name</key><string>E2E Plist</string><key>settings</key><array><dict><key>settings</key><dict><key>background</key><string>#101010</string></dict></dict>${rule('entity.name.function, support.function', '#ff1100')}${rule('comment', '#00ee22')}</array></dict></plist>\n`)
fs.writeFileSync(path.join(themes, 'json-color-theme.json'), JSON.stringify({name: 'E2E Json', type: 'dark', tokenColors: './plist.tmTheme', semanticTokenColors: {parameter: '#123123'}}))
// As a workspace of several folders (as a project's usually is): the
// project's, and its map opened as a folder.
const workspaceFile = path.join(out, 'e2e.code-workspace')
fs.writeFileSync(workspaceFile, JSON.stringify({folders: [{path: workspace}, {name: 'map.w3x', uri: `wc3map:${path.join(workspace, 'map.w3x')}`}]}))
const args = [
    workspaceFile,
    `--extensionDevelopmentPath=${ext}`,
    `--extensionDevelopmentPath=${themes}`,
    `--extensionTestsPath=${path.join(__dirname, process.env.E2E_SUITE || 'suite.js')}`,
    `--user-data-dir=${path.join(profile, 'u')}`,
    `--extensions-dir=${path.join(profile, 'x')}`,
    '--disable-extensions',
    '--disable-workspace-trust',
    // (Drawn under other windows too: several runs at once.)
    '--disable-renderer-backgrounding',
    '--disable-background-timer-throttling',
    '--disable-backgrounding-occluded-windows',
    '--skip-welcome',
    '--skip-release-notes',
    '--new-window',
]
console.log(`VS Code on ${workspace} (out: ${out})`)
const child = spawn(code, args, {env: {...process.env, E2E_STEPS: which, E2E_OUT: out, E2E_MAP: path.join(workspace, 'map.w3x'), ELECTRON_RUN_AS_NODE: ''}, stdio: ['ignore', 'pipe', 'pipe']})
child.stdout.on('data', d => process.env.E2E_VERBOSE && process.stderr.write(d))
child.stderr.on('data', d => process.env.E2E_VERBOSE && process.stderr.write(d))
// The screenshots the tests ask for (`shot.request`: the file to write).
const request = path.join(out, 'shot.request')
const watcher = setInterval(() => {
    if (!fs.existsSync(request)) return
    const file = fs.readFileSync(request, 'utf8')
    fs.rmSync(request, {force: true})
    const done = said => fs.writeFileSync(path.join(out, 'shot.done'), said)
    const failed = e => e.message.split('\n').slice(1).join(' ') || e.message
    // This VS Code's window alone (its biggest, by its process), never the
    // whole screen: what else is on it isn't the tests'.
    const find = `ObjC.import("CoreGraphics"); const l = ObjC.deepUnwrap(ObjC.castRefToObject($.CGWindowListCopyWindowInfo($.kCGWindowListOptionOnScreenOnly, 0))); const w = l.filter(w => w.kCGWindowOwnerPID === ${child.pid} && w.kCGWindowLayer === 0).sort((a, b) => b.kCGWindowBounds.Width * b.kCGWindowBounds.Height - a.kCGWindowBounds.Width * a.kCGWindowBounds.Height)[0]; w ? String(w.kCGWindowNumber) : ""`
    execFile('osascript', ['-l', 'JavaScript', '-e', find], (e, id) => {
        if (e) return done(failed(e))
        if (!id.trim()) return done('no window of this VS Code on the screen')
        execFile('screencapture', ['-x', '-o', `-l${id.trim()}`, file], e => done(e ? failed(e) : ''))
    })
}, 100)
child.on('exit', status => {
    clearInterval(watcher)
    fs.rmSync(profile, {recursive: true, force: true})
    const log = path.join(out, 'log.txt')
    if (fs.existsSync(log)) process.stdout.write(fs.readFileSync(log, 'utf8'))
    const shots = fs.readdirSync(out).filter(f => f.endsWith('.png')).map(f => path.join(out, f))
    if (shots.length) console.log(`screenshots:\n  ${shots.join('\n  ')}`)
    console.log(status === 0 ? 'passed' : `failed (${status})`)
    process.exit(status ?? 1)
})
