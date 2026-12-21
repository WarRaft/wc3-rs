# WC3 — a Warcraft III map editor in VS Code

A map as a project of plain files: scripts, triggers, object data,
terrain, placed units and doodads, imports. Edit them here, keep them
under version control, and build them into a `.w3x`. You get the code and
the map in one place, with a World Editor of its own.

<a href="https://send.monobank.ua/jar/7uKvD6jK8T"><img src="https://raw.githubusercontent.com/WarRaft/wc3-rs/main/extension/images/donate.png" alt="Donate via monobank jar" width="200" height="52"></a>

![The World Editor](https://raw.githubusercontent.com/WarRaft/wc3-rs/main/extension/images/screens/world-editor.png)

## Features

- **World Editor.** The map's terrain, placed units and doodads, regions,
  cameras and sounds, drawn as the game draws them. It also has the map's
  info, the object editor and Test Map.
- **Object editor.** Units, items, abilities, buffs, doodads,
  destructables and upgrades. You see every field as the game reads it,
  with icons, lists and reset to default.
- **GUI triggers.** A map's `war3map.wtg`, or triggers kept as `.trg`
  files, shown as the World Editor shows them, with the JASS they make
  beside them.
- **JASS, vJASS, Zinc, Lua and AngelScript.** Highlighting, live errors
  and warnings, go to definition, find references, rename, outline and
  formatting, across the whole project.
- **Every file as text.** Object data, map info, regions, cameras,
  sounds and string tables are editable text that is checked as
  you type and written back to the binary file on save.
- **Maps as folders.** Open a `.w3x` like a folder, or turn it into a
  project (`wc3.bni`) built back into a map.
- **Models and textures.** A model viewer for `.mdx`/`.mdl` with
  animations, particles and team colors. An image viewer for BLP, DDS,
  TGA and PNG with mipmaps, channels, icon frames, grid cut and
  background removal.
- **The game's files.** Browse the game's archives (MPQ, and Reforged's
  CASC) and open anything inside them.
- **SLK tables** as a grid, and **FDF** frame definitions with
  highlighting.
- **Publish to [WarRaft](https://warraft.org)** straight from the editor.

## Getting started

1. Run **WC3: New Project from Map…** from the Command Palette and pick a
   `.w3x`/`.w3m`, or **WC3: New Project…** for a new one.
2. Point `game=` in the project's `wc3.bni` at your Warcraft III folder.
   The editors read names, icons, models and trigger data from it.
3. Click **Open World Editor** on `wc3.bni`, or just open any file of
   the map.

Test Map runs Warcraft III 1.26a on Windows, macOS and Linux with nothing
else to install: the extension has wc3-run, which runs the original game.

## Screenshots

![The object editor](https://raw.githubusercontent.com/WarRaft/wc3-rs/main/extension/images/screens/object-editor.png)

![GUI triggers](https://raw.githubusercontent.com/WarRaft/wc3-rs/main/extension/images/screens/triggers.png)

![JASS](https://raw.githubusercontent.com/WarRaft/wc3-rs/main/extension/images/screens/jass.png)

![Object data as text](https://raw.githubusercontent.com/WarRaft/wc3-rs/main/extension/images/screens/object-data-text.png)

![The model viewer](https://raw.githubusercontent.com/WarRaft/wc3-rs/main/extension/images/screens/model.png)

![The image viewer](https://raw.githubusercontent.com/WarRaft/wc3-rs/main/extension/images/screens/texture.png)

## More

- Full feature list and how it works:
  [github.com/WarRaft/wc3-rs](https://github.com/WarRaft/wc3-rs/tree/main/extension#readme)
- Questions and bugs: [GitHub issues](https://github.com/WarRaft/wc3-rs/issues)
- Maps, models and articles: [warraft.org](https://warraft.org)
