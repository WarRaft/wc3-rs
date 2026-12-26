# Pictures

Every picture, from disk or a map, opens in one viewer: textures, icons,
pathing and shadow maps. The page is `extension/images.js` and
`webview/texture.js`; the server decodes (`server/src/texture.rs`) and makes
icons (`icons.rs`); blp-rs encodes BLP as ijl15.dll does (`ijl_write`, to the
byte).

## What the viewer reads

- BLP, DDS, TGA, PNG, JPEG, GIF, WebP, BMP, TIFF, ICO, PSD (blp-rs `AnyImage`,
  the first frame).
- **Every BLP kind and every mip on its own** (BLP1/BLP2: JPEG, palette with
  0/1/4/8-bit alpha, DXT1/3/5, BGRA), so a damaged mip leaves the others. BLP0
  (beta; mips in `.b00`… files) isn't shown.
- **TGA as the game reads it** (the server's own reader): colour-mapped,
  true-colour, grey, plain or RLE, a run past a row's end, either origin; the
  descriptor's alpha bits don't decide alpha (palette previews say 8 over
  24-bit), a colour past the map is black. All 1594 TGAs known read (1.26's
  archives, Reforged, `../maps`; `server/examples/tga_check.rs`).

## Textures: what the game draws

1.26a; read in Game.dll (names in wc3-run's `symbols`) and seen in the game
with each level its own colour.

- **A BLP is drawn no bigger than 512.** The device's largest side is cut to
  512 (`GxD3d_ReadCaps`; OpenGL's 512 outright); a bigger BLP's levels over it
  are passed by: 1024 and 2048 look as their 512 mip, 1024×256 as 512×128. A
  TGA isn't cut: 1024 is drawn whole.
- **Every mip down to 1×1 is read, one missing and the texture is black** (6 of
  10: black; Blizzard's 6,266 BLPs have all, or, World Editor's icons and
  shadows, one). Levels after the sixth are under 1% of a file: leaving them
  out saves nothing.
- **The base alone isn't safe:** the smaller levels are then whatever the
  memory held (black here): right near, black from afar (512 on 440 units at a
  distance of 4400), black near too at a low texture quality; over 512, black
  always. It would save some 30% (28 to 35% of a file are mips).
- **An icon draws its biggest mip** (filter 1: one level uploaded), at a low
  texture quality the one `miplevel` says. A model, the ground: the mip nearest
  its size on the screen (LOD bias −0.5).
- What makes a file small: its size first (half a side, a quarter of the
  bytes), then the JPEG's quality; not its mips.

## Icons

**An icon is kept as its source alone:** a picture in `[icons] source=`
(`icons` by default, never built into a map), plus a `.bni` of its name when
not made the default way (`[icon]` `set=` and the set's parameters). Its
variants are made when looked up. `[icons] set=` is the default set,
`quality=` BLP's.

- **Sets make variants:** built-in `classic` (64×64 BLP, frames drawn in:
  `BTN`, `DISBTN`, `PASBTN`, `DISPASBTN`, `ATC`, `DISATC`; disabled ones as the
  game's: half colour, half bright, checked on its buttons), `reforged`
  (256×256, no frame, in the map's `_hd.w3mod`), and a project's own (folders
  with `set.bni` in the icons folder). A set names variants (path in the map,
  steps: `fit`, `resize`, `crop`, `key`, `mask`, `overlay`, `underlay`,
  `desaturate`, `brightness`, `contrast`, `opacity`, `tint`), declares
  parameters (`%param%` in paths and step files), may extend another; a file of
  its own in the other's place: frames alone make a set. The syntax:
  `server/src/icons.rs`'s header.
- **Lookup:** `icons::Catalog`, a layer over the game's files and under the
  roots (`icons::Store`; a root's own file of the name wins), so the World
  Editor and every tool see them; cached in `.wc3/icons/` beside `wc3.bni`
  (`.wc3/.gitignore` is `*`), remade when the source, its `.bni`, its set or
  the quality change.
- **Build:** puts in the ones a map file or the script names (any case, `/` or
  `\`, `\\` in a string, any picture extension) and each one's disabled button
  (`CommandButtonsDisabled\DIS…`, asked by the game).
- **The viewer's As Icon:** every set's variants of a picture, editing its
  `.bni` (in its editor when open); the preview follows the text
  (`ClientMsg::Icons`, kind 11 → `Icons`, 136).

## Editing and converting

- **Edit:** crop (dragged), trim uniform edges (clear or the corner's colour),
  square, rotate, flip, resize (a size, nearest powers of two, 64/128/256),
  undo/redo; saved in the file's format or another. Tool icons are FontAwesome,
  named in tooltips.
- **Convert Images…:** BLP (JPEG quality, mips), PNG, TGA or JPEG beside
  themselves, one or a folder at any depth (`texture::convert`,
  `ClientMsg::Convert` kind 10 → `Converted` 135, on the files' thread). A BLP
  is asked what it's for: its longest side (64 an icon, 128 one for 2K and 4K,
  256 a unit or doodad, 512 ground, interface, 0 as it is; `texture::blp_size`;
  MCP `blp_write`'s `side`, 512 by default), never made bigger; always every
  mip ([why](#textures-what-the-game-draws)).

### Grid Cut

A sheet cut into cells (G in the viewer): offset and cell size per side, set by
dragging grid lines by their triangles (the first the offset, any other the
size: its distance from the first over the cells passed) or typed; square cells
on request. Guessed first, Shift+G again (no network: the corner's colour is the
background, runs of content between its lines, their pitch, smaller when the
cells don't fit, the offset centring content). Empty cells are left out; saved to
`<name>_cells/` as `<name>_<row>_<column>` PNG, BLP or TGA. Explorer's Grid Cut…
does sheets and folders (guessed, the last saved, or typed). The arithmetic is
one file for page and extension (`webview/grid.js`); MCP `image_grid_cut`.

## Remove Background

The viewer's, and Explorer's on pictures and folders: `<name>.nobg.png` beside
the picture, made on the user's machine by a network they pick
(`extension/rmbg.js`, [rmbg-rs](../../rmbg-rs/README.md), `cli/src/rmbg.rs`).

- **The extension holds only the list** (`rmbg-models.json`): ONNX Runtime from
  PyPI's `onnxruntime` wheel (1.32; 1.23.2 for Intel Macs, the last built for
  them) and the networks: U2-Netp, Silueta, U2-Net (+human), IS-Net (+anime),
  BiRefNet (lite, general, portrait, massive), BEN2. Downloaded on first use or
  in Background Removal Networks…, hashes checked, offered again when the
  list's hash changes; the user's own `.onnx` in `wc3.rmbg.customModels`. Kept
  in the extension's global storage (`rmbg/`), shared with MCP.
- **The viewer shows the cut live** as settings change (network, mask
  strictness, hard edge, a sticker's outline: width, feather, colour, canvas
  grown: `rmbg_rs::outline`): its own `wc3 rmbg` keeps the mask, so the network
  runs once. Save writes `.nobg.png` and the settings as `wc3.rmbg.*` (`model`,
  `threshold`, `binary` …), which the Explorer's command uses.
- **`wc3 rmbg`:** requests over stdio, the network opened once, killed to
  cancel.

## Pathing and the shadow map

- **Pathing** (`war3map.wpm`, [wpm-rs](../../wpm-rs/README.md)) opens as a
  picture: a pixel a cell (32 world units), north up, as the game's pathing
  textures: red no walking, green no flying, blue no building (white: none).
  **Show** one flag at a time (also blight, no water, boundary, two unused
  bits); under the cursor the cell (from bottom left) and its flags. Save PNG.
- **Shadow map** (`war3map.shd`, [shd-rs](../../shd-rs/README.md)): no header,
  size from `war3map.w3e` beside it (16 pixels a terrain cell). How it's made:
  [World Editor](world-editor.md).

## Left

- The `reforged` icon set isn't checked in the game.
