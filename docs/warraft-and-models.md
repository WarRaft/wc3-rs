# WarRaft and models

What the extension exchanges with the site (warraft.org: assets, previews,
the game's declarations) and the model viewer. Code:
`extension/warraft.js`, `previews.js`, `declarations.js`,
`model-viewer.js` with `webview/model.js`; `server/src/asset_upload.rs`,
`assets.rs`, `declarations.rs`; `editor/src/viewer.rs`. The site's side:
[website-rs](../../website-rs/README.md) ("Asset store", "Bundles").

## Publishing assets

**Publish Asset to WarRaft** (`wc3.publishAsset`; MCP `warraft_upload`) takes
the models and textures picked: a model's portrait beside it and every file
they name, the game's too, found through the project's layers (in no project
the game known), else beside it, uploaded first (`asset_upload.rs`). Which
the site has and which are the game's it says itself, by their pixels. The
site takes the models apart (`POST /api/elements`); what names don't tell
(a picked icon) goes in the post's `settings.bni` (one among the files is
taken: website-rs README "Elements"); several models: a post each, or one.

## Assets in a map

- **Adding:** `wc3.asset.add` (a post's "To my map" or its address) and MCP
  `asset_add` write the asset in the map's `assets.bni` (in a folder root)
  and download its files, by `wc3 asset-add`.
- **Naming:** the map's data names it `bundle:<hash>`, picked from a list in
  the object editor's model and icon fields (`ObjectList` of kinds 100,
  101).
- **Reading:** every view reads it so (a layer over the game, under the
  roots), as does wc3-run; a build puts its files in the map only with
  `compatible=1`, and says what the map names that `assets.bni` hasn't.
- **An asset's section changed** (its textures by hand, `asset_add` over one
  read in place of the game's file): its reference changes, and the map's
  data is moved to the new one (`assets.rs` `moved`, `move_references`:
  paired by name, else by the game's file; the project's folder and folder
  roots, binary files too: a reference is as long as another; another's
  `emitters=` along; an archive root not).
- **A button's texture** (64×64) has its disabled one where the game asks for
  it (`CommandButtonsDisabled\DISbundle:<hash>`; wc3-build `assets`
  `disabled_button`, the `classic` set's `DISBTN` frame).

## Model previews

**WarRaft: Make model previews** (`wc3.makePreviews`, the command palette
only; the site's right `previews`): the site hands out its models without a
preview, each marked taken, and they're drawn in the background, the panel
showing only the progress, with pause and stop. How many at once is found as
it goes (`makePreviews` in `warraft.js`).

- **A post's recolours** of a model (the site's looks) are handed out as
  models are, each by a key of its own, `look` what it's called.
- **The game's models in other textures of the game** (a tree in its tileset's,
  a recoloured murloc) come with `dress` (`[{slot, path}]`): put in the model's
  text before it's drawn (`dressed` in `previews.js`), the file itself undressed.
- **What's made again** the site marks (its `/previews`: by hand, or by
  itself), this command only goes through its queue. It begins by saying the
  versions it draws by (`DRAWER` in `previews.js`, one for portraits, one for
  the rest): what lower ones made is marked. Previews come out better:
  raise that number, nothing else. Only the empty ones do: `blank`, only the
  dressed ones: `dress`, and the site marks those alone.

- **Drawn** in viewers out of sight in frames of one panel
  (`wc3.model.previewHost`), each the editor's page with its scripts inlined:
  the game's as a `wc3game:` file of the project picked (its game's textures),
  a user's downloaded with its textures (`/api/assets/<key>/given`: their
  paths written in). `previews.js` (`fetchModel`, `drawPreview`, `filesOf`)
  is the bridge's `preview` too (MCP `warraft_previews`: a post's models right
  after it's published).
- **With the game alone** of the project picked (`game:<its folder>` among the
  viewer's graphics, `drawn_with` in `viewer.rs`): the first game folder it
  names, without its map, the map's tileset and data, the folders put over the
  game. A map's own `Cliff0.blp` or villager would otherwise be drawn as the
  game's on the site. A user's model names the game's textures of it too.
- **The picture** (`wc3.model.frames`): a 256 px square round what the model
  draws over its animation: a small probe of the whole view first, 0.5% of
  the drawn trimmed at each side, a little room; what goes past the view (a
  spell's wave: the model says less of its size than it draws) seen from
  farther, till it's all in. `Stand` round as an animated
  WebP of 45 frames at most (libwebp's encoder in `wc3 model`, `capture.rs`: a
  frame only what changed), none for a model that doesn't move. The
  still is its first frame, but a spell's effect is empty there (its particles
  aren't out yet): when less than half of the most is drawn, the frame with
  the most (`stillAt` in `model.js`). Nothing in `Stand` at all: the
  animation with the most.
- **Tests:** e2e `user-previews` (the MCP server's, a local site's post),
  `preview-dress` (the game's in other textures), `preview-game` (nothing of the
  project's map in them), `preview-glow` (what shows through),
  `preview-effect` (a spell's still, an animation of a moment).

## The game's declarations

Doc comments are read by jass-rs (`doc`): hover, `@rawcode`, `@color`,
`@file`, `@frame`, `@pure`/`@effect`. The game's names have theirs on
warraft.org, a post each; the extension asks for them as they're wanted and
keeps them (`extension/declarations.js`: its header has the exchange, the
hourly check of versions, `WC3: Check the Game's Declarations`, where
`wc3 mcp` finds the kept file).

- **Not built in:** a name never asked for has no description, no post, no
  `@pure` (each native `write`).
- **In the server** (`declarations.rs`: jass-rs's base) names looked up and
  lacking are sent once (kind 137), before the answer that wanted them. Those
  given (kind 12) other than before: the files that name one are read again,
  every file's names checked again; a post's tags alone changed: nothing is.
- **A hover** on one ends with a link to its post (its comments, what others
  found): `[warraft.org: Name, comments](…/post/<id>)`.

## Model viewer

Editing (mdx-rs `edit`, MCP `mdx_edit`/`mdx_write`) and the viewer
(`wc3 model`) have what Retera's Model Studio and WhiteoutFlakes' viewer
offer for Warcraft III, but for what's [left](#left). The page's ways of
editing, tools and mouse: `webview/model.js`'s header.

- **A model in no project** (`wc3.bni`) has a line over all the rest, Game:
  the folder its textures and sounds of the game come from, the last one
  chosen (else the first known), another picked there; one for all such views
  (`viewer::OUTSIDE`).
- **Side panels** (`.side-panel`):
  - Materials: geosets, layers with their texture's picture, texture
    animations.
  - Textures: each its picture as drawn, file or replaceable, wraps, the
    materials using it; opened: the map's file, or one beside the model,
    else the game's via `wc3.storage.openFile`.
  - Sanity test: mdx-m3-viewer's (`webview/sanity/sanity.js`: its built page
    without the page, `window.mdxSanity`), run on the text as MDX (the
    viewer's `mdx` export: its MDL reader is older than ours), again on each
    change.

## Left

One model picker wherever a model is named is in the
[README's plan](../README.md#plan).

- WhiteoutFlakes' renderer lighting: IBL, shadows, bloom, depth of field.
