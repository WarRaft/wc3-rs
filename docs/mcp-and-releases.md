# MCP, releases, tests in the editor

How `wc3 mcp` is run (its tools: [wc3-mcp](../../wc3-mcp/README.md)), how a
release is made (`server/publish.sh`), and the extension's tests in a real
VS Code (`extension/e2e/`).

## MCP

- **One binary** per system, `wc3` (`cli/`, over `wc3_server` and
  `wc3_mcp`): `server/build.sh` puts
  `wc3-{macos,linux,linux-arm64,windows.exe}` in `extension/bin/`.
  `wc3-server` and `wc3-mcp` still build alone for tests.
- **In VS Code:** the extension registers `wc3 mcp`
  (`contributes.mcpServerDefinitionProviders`, id `wc3`, `registerMcp` in
  `extension.js`), started in the first workspace folder. Without a packaged
  binary it takes `wc3` from cargo's build folder's `{release,debug}`
  (`cargoTarget`: `cargo metadata` in `cli/`; under Work one folder shared by
  the projects, `Work/target`).
- **Claude Code in this repository:** `.mcp.json` runs
  `extension/bin/wc3-macos mcp` (on Linux/Windows point it at
  `wc3-linux`/`wc3-windows.exe`): build first (`server/build-mac.sh`),
  restart Claude Code after a build. In a map's project it's `~/.wc3/bin/wc3`
  ([code](code.md#refactoring)).
- **The tools answer as the editor does:** game files through `game` and
  `roots` when given, else the file's project settings, the same rule for
  a map that isn't a root (`game::Lookup::for_file`, shared with
  `Workspace::lookup`); the code tools use `wc3_server` in process
  (`code_check`, `jass_rename`, `jass_natives`, `code_definition`,
  `code_references`, `code_symbols` by `index::at` / `index::matches`).

## Releases

`server/publish.sh`, all from the developer's Mac (GitHub's Mac runners were
waited for, or never came). It refuses while a crate it's built from has
changes or isn't pushed. The Marketplace's token is `vsce login warraft`'s.

1. The version a patch up in `extension/package.json`, committed and tagged
   (put back if anything fails before publishing).
2. Every system's binary by `build.sh` (its `package-*.sh`: Linux x86-64 and
   ARM64 by messense's cross toolchains).
3. A package per platform with its binary alone, from the commit's files:
   `win32-x64`, `win32-arm64` (the same x64 file, which Windows 11 on ARM
   runs); `linux-x64`, `linux-arm64`; `darwin-x64`, `darwin-arm64` (the same
   universal file). Its page is `extension/MARKETPLACE.md`, pictures
   `extension/images/screens` from GitHub (taken with `E2E_ZOOM=2`).
4. The push, the Marketplace, and a GitHub release with the binaries for MCP
   clients without the extension
   (`releases/latest/download/wc3-{macos,linux,linux-arm64,windows.exe}`).

`.github/workflows/build.yml` only checks every push to main: Linux (in
manylinux_2_28, both started there) and Windows build.

## Tests in the editor

`extension/e2e/run.js` runs the extension in a VS Code of its own (the
installed one, `VSCODE` else `/Applications/Visual Studio Code.app`; its
own profile and extensions folder in a temp folder, no other extension,
its own window filling the screen), the language server from
`extension/bin/` (`server/build-mac.sh` first), on a copy of a map
(Diablo III beta by default) in a folder with a `wc3.bni` naming the game
(`WC3_GAME`).

- `cd extension && npm run e2e` (`node e2e/run.js [map.w3x] [all |
  current | step,step...]`); `npm run e2e:current` runs `suite.js`'s
  `CURRENT`.
- **Only the work in hand has steps;** a step goes when its work is done.
  Each step of `STEPS` has a name, says whether it uses the World Editor
  (opened before the first such step, closed after the last) and the
  steps it needs.
- `suite.js` drives it as a user: the trigger editors take page messages
  through the extension's `test` export (`triggerEditors`); the World
  Editor page by `page(message)`, answers in `state()`; checks are on
  documents, diagnostics and the map on disk.
- Output: `<out>/log.txt` (`E2E_OUT`, else a temp folder), printed at the
  end; screenshots `<out>/*.png` by macOS's `screencapture` (the terminal
  needs Screen Recording).
- Reforged: `WC3_GAME=<its folder> E2E_HD=1` (`E2E_LOCALE` for its
  `locale=`); steps check what doesn't depend on the language (ids, not
  names).
