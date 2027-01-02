use super::*;
use crate::pathing::Meet;
use crate::testdir::{self, TestDir};

/// A save, a file none of the roots has put in the first, as the editor
/// offers first.
fn save(s: &mut Session) -> Vec<ServerMsg> {
    let msgs = s.save();
    if !msgs.iter().any(|m| matches!(m, ServerMsg::Missing(_))) {
        return msgs;
    }
    // What the page gets: the first's (but where it asks), then the second's.
    let first = s.project.roots[0].clone();
    let mut out: Vec<ServerMsg> = msgs.into_iter().filter(|m| !matches!(m, ServerMsg::Missing(_) | ServerMsg::State(_))).collect();
    out.extend(s.save_into(first));
    out
}

#[test]
fn opens_the_map_of_its_roots() {
    let dir = TestDir::new("session");
    dir.write("wc3.bni", b"[map]\nroot=map\n");
    dir.write("map/war3map.w3e", &testdir::terrain());
    dir.write("map/war3map.w3i", &testdir::info());
    dir.write("map/war3map.wts", b"STRING 1\n{\nMy Map\n}\n");
    let s = Session::open(dir.path()).unwrap();
    let ServerMsg::Map(m) = s.map_msg() else { panic!() };
    assert_eq!((m.name.as_str(), m.author.as_str()), ("My Map", "Someone"));
    assert_eq!((m.width, m.height, m.tileset.as_str()), (3, 2, "L"));
    // No game: only the tables it hasn't.
    assert!(m.notes.iter().all(|n| n.starts_with("No TerrainArt")), "{:?}", m.notes);
}

#[test]
fn a_later_root_shadows_an_earlier_one() {
    let dir = TestDir::new("session-layers");
    dir.write("wc3.bni", b"[map]\nroot=base\nroot=over\n");
    dir.write("base/war3map.w3e", &testdir::terrain());
    let mut info = w3i_rs::parse(&testdir::info()).unwrap();
    info.name = "Over".into();
    dir.write("over/war3map.w3i", &info.to_bytes().unwrap());
    let ServerMsg::Map(m) = Session::open(dir.path()).unwrap().map_msg() else { panic!() };
    assert_eq!(m.name, "Over");
}

#[test]
fn says_why_it_cant_open() {
    let dir = TestDir::new("session-errors");
    assert!(Session::open(dir.path()).err().unwrap().contains("Can't read"));
    dir.write("wc3.bni", b"[project]\n");
    assert!(Session::open(dir.path()).err().unwrap().contains("no [map] root="));
    dir.write("wc3.bni", b"[map]\nroot=map\n");
    dir.write("map/war3map.w3i", &testdir::info());
    assert!(Session::open(dir.path()).err().unwrap().contains("no war3map.w3e"));
    // Without its info it opens, said.
    std::fs::remove_file(dir.path().join("map/war3map.w3i")).unwrap();
    dir.write("map/war3map.w3e", &testdir::terrain());
    let ServerMsg::Map(m) = Session::open(dir.path()).unwrap().map_msg() else { panic!() };
    assert_eq!(m.notes[0], "The map has no war3map.w3i.");
}

#[test]
fn the_terrain_drawn_with_the_tables_of_the_roots() {
    let dir = TestDir::new("session-draw");
    dir.write("wc3.bni", b"[map]\nroot=map\n");
    dir.write("map/war3map.w3e", &testdir::terrain());
    dir.write("map/TerrainArt/Terrain.slk", &testdir::slk(&[&["tileID", "dir", "file"], &["Ldrt", "T", "Dirt"]]));
    dir.write("map/TerrainArt/CliffTypes.slk", &testdir::slk(&[&["cliffID", "groundTile"], &["CLdi", "Ldrt"]]));
    dir.write("map/T/Dirt.blp", &testdir::tga(8, 4, |_, _| [9, 9, 9, 255]));
    let mut s = Session::open(dir.path()).unwrap();
    let msgs = s.draw();
    let [ServerMsg::Ground(g), ServerMsg::Water(w), ServerMsg::Cliffs(c), ServerMsg::Terrain(t), ServerMsg::Objects(o), ServerMsg::Instances(_), ServerMsg::Shades(_), ServerMsg::Groups(_), ServerMsg::Overlays(v), ServerMsg::Palette(_), ServerMsg::ObjectPalette(_), ServerMsg::Sounds(_), ServerMsg::Follow(f), ServerMsg::Light(l), ServerMsg::Sky(..), ServerMsg::State(st)] = &msgs[..] else { panic!("{} messages", msgs.len()) };
    assert_eq!(st, &StateMsg::default());
    // No game: no day and night (the view's own light), said.
    assert!(l.terrain.is_empty() && l.notes.iter().any(|n| n.contains("TerrainLights")), "{:?}", l.notes);
    // The pieces with a text form, where they are (the terrain) or would
    // be, at the top root (the map has none of the others).
    assert_eq!(f.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>(), ["war3map.w3e", "war3map.doo", "war3mapUnits.doo", "war3map.w3r", "war3map.w3c", "war3map.w3s", "war3map.w3u", "war3map.w3t", "war3map.w3b", "war3map.w3d", "war3map.w3a", "war3map.w3h", "war3map.w3q", "war3map.wts", "war3map.w3i", "war3mapMisc.txt", "war3mapSkin.txt"]);
    assert!(f[1].1.ends_with("map/war3map.doo"), "{f:?}");
    // Nothing placed; the minimap a pixel a corner.
    assert!(o.models.is_empty() && o.notes.is_empty());
    assert_eq!((v.minimap.width, v.minimap.height, v.minimap.data.len()), (3, 2, 24));
    // No cliff on it; its one cliff texture isn't in the roots.
    assert!(c.meshes.is_empty() && c.texture_paths.len() == 1 && !c.texture_paths[0].1.is_empty());
    assert_eq!(g.textures.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), ["Ldrt", "blight"]);
    assert!(g.textures[0].error.is_empty() && g.textures[0].extended);
    assert!(g.textures[1].error.contains("blight"), "{}", g.textures[1].error);
    assert!(w.error.contains("Water.slk"), "{}", w.error);
    assert_eq!((t.width, t.height, t.tiles.len()), (3, 2, 2));
    // Every message goes over the wire and back.
    for m in &msgs {
        let frame = m.encode();
        let (kind, body) = crate::protocol::read_frame(&mut &frame[..]).unwrap().unwrap();
        assert_eq!(&ServerMsg::decode(kind, &body).unwrap().unwrap(), m);
    }
}

/// A real map with a real game: `WC3_PROJECT` (a folder with a wc3.bni
/// naming them); skipped without it.
#[test]
fn a_real_map_draws_with_its_textures() {
    let Some(root) = std::env::var_os("WC3_PROJECT") else { return };
    let start = std::time::Instant::now();
    let mut s = Session::open(Path::new(&root)).unwrap();
    let msgs = s.draw();
    eprintln!("drawn in {:?}; notes: {:?}", start.elapsed(), s.notes);
    for m in &msgs {
        match m {
            ServerMsg::Ground(g) => {
                for t in &g.textures {
                    eprintln!("  {} {} {}+{} {}", t.id, t.path, t.first, t.count, t.error);
                }
                assert!(g.textures.iter().all(|t| t.error.is_empty()));
            }
            ServerMsg::Water(w) => {
                eprintln!("  water: {} frames of {}, {:?} {}", w.frames.count, w.frames.size, w.colors, w.error);
                assert!(w.error.is_empty());
            }
            ServerMsg::Cliffs(c) => {
                let placed: usize = c.meshes.iter().map(|m| m.instances.len() / 4).sum();
                eprintln!("  cliffs: {} models, {placed} placed, textures {:?}, notes {:?}", c.meshes.len(), c.texture_paths, c.notes);
                assert!(c.meshes.iter().all(|m| m.error.is_empty()) && c.texture_paths.iter().all(|(_, e)| e.is_empty()));
            }
            ServerMsg::Objects(o) => {
                let placed: usize = o.models.iter().map(|m| m.instances.len() / crate::placed::INSTANCE).sum();
                let pixels: usize = o.textures.iter().map(|t| t.rgba.len()).sum();
                eprintln!("  objects: {} models, {placed} placed, {} textures ({pixels} bytes), notes {:?}", o.models.len(), o.textures.len(), o.notes);
                let animated: Vec<_> = o.models.iter().filter_map(|m| m.anim.as_ref()).collect();
                let floats: usize = animated.iter().map(|a| a.matrices.len()).sum();
                eprintln!("  animated: {} models, {} matrix bytes, frames max {:?}", animated.len(), floats * 4, animated.iter().map(|a| a.frames).max());
                for e in o.models.iter().filter(|m| !m.error.is_empty()).map(|m| &m.error).chain(o.textures.iter().filter(|t| !t.error.is_empty()).map(|t| &t.error)).take(10) {
                    eprintln!("    {e}");
                }
            }
            ServerMsg::Terrain(t) => eprintln!("  terrain {} x {}, {} cliff tiles", t.width, t.height, t.tile_flags.iter().filter(|f| **f & 1 != 0).count()),
            _ => {}
        }
        eprintln!("  {} bytes", m.encode().len());
    }
}

/// A brush where a ray from above meets the ground, at (1, 0.5).
fn raise(s: &mut Session, start: bool) -> Vec<ServerMsg> {
    let brush = crate::edit::Brush { tool: crate::edit::Tool::Raise, size: 4.0, strength: 1.0, texture: None, cliff: -1, flags: 0, variation: -1, pull: true, again: false, shape: crate::edit::Shape::Circle, mask: Vec::new() };
    s.brush([1.0, 0.5, 10.0], [0.0, 0.0, -1.0], &brush, start)
}

/// The terrain saved where it came from, the minimap in none of the
/// roots (a new map, a repository's sources): into `.generated`, in the
/// `.gitignore`, nothing asked; a build puts it in the map.
#[test]
fn the_minimap_no_root_has_goes_into_generated() {
    let dir = TestDir::new("session-minimap-generated");
    dir.write("wc3.bni", b"[map]\nroot=map\n");
    dir.write("map/war3map.w3e", &testdir::terrain());
    dir.write("map/war3map.w3i", &testdir::info());
    // The pathing a brush paints is the map's own: it has its file.
    dir.write("map/war3map.wpm", &wpm_rs::Pathing { version: 0, width: 8, height: 4, cells: vec![0; 32] }.to_bytes().unwrap());
    let mut s = Session::open(dir.path()).unwrap();
    s.draw();
    raise(&mut s, true);
    s.stroke_end();
    let msgs = s.save();
    assert!(!msgs.iter().any(|m| matches!(m, ServerMsg::Missing(_))), "{msgs:?}");
    assert!(matches!(msgs.last(), Some(ServerMsg::State(st)) if !st.dirty && st.message.contains("war3mapMap.blp")), "{:?}", msgs.last());
    assert!(dir.path().join(".generated/war3mapMap.blp").exists() && dir.path().join(".generated/war3map.mmp").exists());
    assert!(!dir.path().join("map/war3mapMap.blp").exists());
    // The shadows too, told to the page.
    assert_eq!(std::fs::read(dir.path().join(".generated/war3map.shd")).unwrap().len(), 8 * 4);
    assert!(msgs.iter().any(|m| matches!(m, ServerMsg::Light(l) if (l.shadows.width, l.shadows.height) == (8, 4))));
    assert_eq!(std::fs::read_to_string(dir.path().join(".gitignore")).unwrap(), ".generated/\n");
    // Saved again: the .gitignore keeps one line.
    raise(&mut s, true);
    s.stroke_end();
    s.save();
    assert_eq!(std::fs::read_to_string(dir.path().join(".gitignore")).unwrap(), ".generated/\n");
}

#[test]
fn a_brush_then_undo_then_save_where_the_terrain_came_from() {
    let dir = TestDir::new("session-edit");
    dir.write("wc3.bni", b"[map]\nroot=base\nroot=over\n");
    dir.write("base/war3map.w3e", &testdir::terrain());
    std::fs::create_dir_all(dir.path().join("over")).unwrap();
    let mut s = Session::open(dir.path()).unwrap();
    s.draw();
    let msgs = raise(&mut s, true);
    // The terrain again (no new ground textures), and the state.
    // (and what's placed, on it as it is now).
    assert!(matches!(&msgs[..], [ServerMsg::Cliffs(c), ServerMsg::Terrain(t), ServerMsg::Instances(_), ServerMsg::Groups(_), ServerMsg::State(st)] if c.textures.count == 0 && t.heights[1] > 0.0 && st.dirty && !st.undo), "{msgs:?}");
    s.stroke_end();
    let msgs = s.undo(false);
    assert!(matches!(msgs.last(), Some(ServerMsg::State(st)) if st.redo && !st.undo));
    s.undo(true);
    // Saved into base, where it came from, not over it; the pathing made
    // with it (the map had none: asked where, into the first root), the
    // overlays again.
    let saved = save(&mut s);
    assert!(
        matches!(&saved[..], [ServerMsg::Overlays(_), ServerMsg::Light(_), ServerMsg::State(st)] if !st.dirty && st.message.contains("base/war3map.w3e") && st.message.contains("base/war3map.wpm")),
        "{saved:?}"
    );
    let back = w3e_rs::parse(&std::fs::read(dir.path().join("base/war3map.w3e")).unwrap()).unwrap();
    assert!(back.point(1, 0).unwrap().height > 0x2000);
    assert!(!dir.path().join("over/war3map.w3e").exists());
}

#[test]
fn a_terrain_from_the_game_is_asked_where_then_saved_there() {
    let dir = TestDir::new("session-edit-game");
    dir.write("wc3.bni", b"[project]\ngame=game\n\n[map]\nroot=map\n");
    dir.write("game/war3map.w3e", &testdir::terrain());
    std::fs::create_dir_all(dir.path().join("map")).unwrap();
    let mut s = Session::open(dir.path()).unwrap();
    s.draw();
    raise(&mut s, true);
    assert!(s.save().iter().any(|m| matches!(m, ServerMsg::Missing(rows) if rows.contains(&("save".into(), "war3map.w3e".into())))));
    assert!(!dir.path().join("map/war3map.w3e").exists());
    save(&mut s);
    assert!(dir.path().join("map/war3map.w3e").exists());
}

#[test]
fn the_doodad_palettes_random_rotation_and_scale() {
    use crate::session::{Random, Scale};
    let dir = TestDir::new("session-random");
    dir.write("wc3.bni", b"[map]\nroot=map\n");
    dir.write("map/war3map.w3e", &testdir::terrain());
    // A free one, one of a fixed rotation, one whose pathing isn't square.
    dir.write("map/Doodads/Doodads.slk", &testdir::slk(&[
        &["doodID", "file", "numVar", "fixedRot", "minScale", "maxScale", "pathTex", "defScale", "canPlaceRandScale"],
        &["LTrc", "Doodads\\Rock", "1", "-1", "0.8", "1.2", "", "1", "1"],
        &["LTfx", "Doodads\\Rock", "1", "90", "0.8", "1.2", "", "1.1", "0"],
        &["LTwl", "Doodads\\Rock", "1", "-1", "1", "1", "Wall.tga", "1", "1"],
    ]));
    dir.write("map/Wall.tga", &testdir::tga(2, 1, |_, _| [255; 4]));
    let mut s = Session::open(dir.path()).unwrap();
    s.draw();
    let down = [0.0, 0.0, -1.0];
    let all = Random { rotation: true, scale: Scale::Symmetric };
    let quarter = std::f32::consts::FRAC_PI_2;
    for _ in 0..8 {
        s.place_step(true, Meet::Blocked, 0, "LTrc", 0, all, &Default::default(), [1.0, 0.5, 10.0], down);
        s.place_step(true, Meet::Blocked, 0, "LTfx", 0, all, &Default::default(), [1.0, 0.5, 10.0], down);
        s.place_step(true, Meet::Blocked, 0, "LTwl", 0, all, &Default::default(), [1.0, 0.5, 10.0], down);
    }
    let d = &s.placed.doodads.as_ref().unwrap().doodads;
    let of = |id: &'static str| d.iter().filter(move |x| x.placement.id.to_string() == id).map(|x| x.placement);
    assert!(of("LTrc").all(|p| (0.8..=1.2).contains(&p.scale[0]) && p.scale[0] == p.scale[2] && (0.0..std::f32::consts::TAU).contains(&p.angle)));
    // By chance: not all alike.
    assert!(of("LTrc").map(|p| p.angle.to_bits()).collect::<std::collections::HashSet<_>>().len() > 1);
    // A fixed rotation; its scale 1 (its `defScale` the game's to times),
    // no chance allowed.
    assert!(of("LTfx").all(|p| (p.angle - quarter).abs() < 1e-5 && p.scale == [1.0; 3]));
    assert!(of("LTwl").all(|p| ((p.angle / quarter) - (p.angle / quarter).round()).abs() < 1e-4));
    // Without the buttons: 270°, its own size; Z alone and XY alone.
    s.place_step(true, Meet::Blocked, 0, "LTrc", 0, Random::default(), &Default::default(), [1.0, 0.5, 10.0], down);
    s.place_step(true, Meet::Blocked, 0, "LTrc", 0, Random { rotation: false, scale: Scale::Z }, &Default::default(), [1.0, 0.5, 10.0], down);
    s.place_step(true, Meet::Blocked, 0, "LTrc", 0, Random { rotation: false, scale: Scale::Xy }, &Default::default(), [1.0, 0.5, 10.0], down);
    let d = &s.placed.doodads.as_ref().unwrap().doodads;
    let n = d.len();
    assert_eq!((d[n - 3].placement.angle, d[n - 3].placement.scale), (270f32.to_radians(), [1.0; 3]));
    assert_eq!(d[n - 2].placement.scale[..2], [1.0, 1.0]);
    assert!(d[n - 1].placement.scale[2] == 1.0 && d[n - 1].placement.scale[0] == d[n - 1].placement.scale[1]);
    assert_eq!(Random::from_byte(all.to_byte()), all);
}

#[test]
fn things_placed_moved_turned_deleted_undone_and_saved() {
    let dir = TestDir::new("session-things");
    dir.write("wc3.bni", b"[map]\nroot=map\n");
    dir.write("map/war3map.w3e", &testdir::terrain());
    dir.write("map/Doodads/Doodads.slk", &testdir::slk(&[&["doodID", "file", "numVar"], &["LTrc", "Doodads\\Rock", "1"]]));
    let mut s = Session::open(dir.path()).unwrap();
    s.draw();
    let down = [0.0, 0.0, -1.0];
    // Placed at (1, 0.5) cells: (0, 0) in the game's units.
    let msgs = s.place_step(true, Meet::Blocked, 0, "LTrc", 0, Default::default(), &Default::default(), [1.0, 0.5, 10.0], down);
    assert!(matches!(msgs.last(), Some(ServerMsg::State(st)) if st.dirty && st.undo && st.message.is_empty()), "{msgs:?}");
    let d = &s.placed.doodads.as_ref().unwrap().doodads;
    assert_eq!((d.len(), d[0].placement.x, d[0].placement.y, d[0].number), (1, 0.0, 0.0, 0));
    // Moved in a drag of two steps: one undo for it.
    s.move_thing(0, 0, [1.5, 0.5, 10.0], down, true);
    s.move_thing(0, 0, [2.0, 0.5, 10.0], down, false);
    s.stroke_end();
    assert_eq!(s.placed.doodads.as_ref().unwrap().doodads[0].placement.x, 128.0);
    s.rotate(0, 0, std::f32::consts::PI);
    assert!((s.placed.doodads.as_ref().unwrap().doodads[0].placement.angle - std::f32::consts::FRAC_PI_2).abs() < 1e-5);
    s.undo(false);
    s.undo(false);
    assert_eq!(s.placed.doodads.as_ref().unwrap().doodads[0].placement.x, 0.0);
    s.undo(true);
    s.undo(true);
    assert!(matches!(s.delete(0, 9).last(), Some(ServerMsg::State(st)) if st.message.contains("no thing 9")));
    s.delete(0, 0);
    assert!(s.placed.doodads.as_ref().unwrap().doodads.is_empty());
    s.undo(false);
    // Saved: the doodads' file made, into the root, and the pathing; the
    // terrain untouched.
    let saved = save(&mut s);
    assert!(
        matches!(saved.last(), Some(ServerMsg::State(st)) if st.message.contains("war3map.doo") && st.message.contains("war3map.wpm") && !st.message.contains("w3e")),
        "{saved:?}"
    );
    let back = doo_rs::parse_doodads_any(&std::fs::read(dir.path().join("map/war3map.doo")).unwrap()).unwrap();
    assert_eq!(back.doodads.len(), 1);
    // The minimap's picture made again with them: 256 by 256.
    let blp = wc3_server::texture::decode(&std::fs::read(dir.path().join(".generated/war3mapMap.blp")).unwrap());
    assert_eq!((blp.version.as_str(), blp.width, blp.height), ("BLP1", 256, 256));
    assert_eq!(back.doodads[0].placement.x, 128.0);
}

#[test]
fn regions_drawn_moved_resized_renamed_deleted_and_pathing_painted() {
    let dir = TestDir::new("session-regions");
    dir.write("wc3.bni", b"[map]\nroot=map\n");
    dir.write("map/war3map.w3e", &testdir::terrain());
    // A pathing map: 8 by 4 cells, nothing forbidden.
    let pathing = wpm_rs::Pathing { version: 0, width: 8, height: 4, cells: vec![0; 32] };
    dir.write("map/war3map.wpm", &pathing.to_bytes().unwrap());
    let mut s = Session::open(dir.path()).unwrap();
    s.draw();
    let down = [0.0, 0.0, -1.0];
    // Cells (0, 0) to (1.3, 0.8): -128, -64 to 38.4, 38.4: on the grid of 32.
    s.region_drag(true, 0, -1, ([0.0, 0.0, 9.0], down), ([0.5, 0.5, 9.0], down));
    s.region_drag(false, 0, -1, ([0.0, 0.0, 9.0], down), ([1.3, 0.8, 9.0], down));
    s.stroke_end();
    let r = &s.placed.regions.as_ref().unwrap().regions;
    assert_eq!((r.len(), r[0].name.as_str()), (1, "Region 000"));
    assert_eq!([r[0].left, r[0].bottom, r[0].right, r[0].top], [-128.0, -64.0, 32.0, 32.0]);
    // Moved a cell right; its top right corner to (1.5, 1) cells.
    s.region_drag(true, 1, 0, ([0.5, 0.5, 9.0], down), ([1.5, 0.5, 9.0], down));
    let r = &s.placed.regions.as_ref().unwrap().regions[0];
    assert_eq!([r.left, r.right], [0.0, 160.0]);
    s.region_drag(true, 2, 0, ([1.9, 0.9, 9.0], down), ([1.5, 1.0, 9.0], down));
    let r = &s.placed.regions.as_ref().unwrap().regions[0];
    assert_eq!([r.left, r.bottom, r.right, r.top], [0.0, -64.0, 64.0, 64.0]);
    s.region_rename(0, "Spawn");
    assert!(matches!(s.region_rename(0, " ").last(), Some(ServerMsg::State(st)) if st.message.contains("needs a name")));
    // A click on the ground in it says it.
    let picked = s.pick([1.0, 0.5, 9.0], down, &Default::default(), true, None, 15);
    assert_eq!(picked.region, Some(0));
    assert!(picked.text.contains("in Spawn"), "{}", picked.text);
    // Pathing: no building painted where the brush is.
    let brush = crate::edit::Brush { tool: crate::edit::Tool::PathingOn, size: 1.0, strength: 0.0, texture: None, cliff: -1, flags: 8, variation: -1, pull: true, again: false, shape: crate::edit::Shape::Circle, mask: Vec::new() };
    let msgs = s.brush([1.0, 0.5, 9.0], down, &brush, true);
    assert!(matches!(&msgs[..], [ServerMsg::Overlays(o), ServerMsg::State(st)] if o.pathing.data.contains(&8) && st.dirty));
    s.stroke_end();
    s.region_delete(0);
    assert!(s.placed.regions.as_ref().unwrap().regions.is_empty());
    s.undo(false);
    assert_eq!(s.placed.regions.as_ref().unwrap().regions[0].name, "Spawn");
    // Saved: both files, the terrain untouched.
    let saved = save(&mut s);
    assert!(matches!(&saved[..], [ServerMsg::State(st)] if st.message.contains("war3map.w3r") && st.message.contains("war3map.wpm") && !st.message.contains("w3e")), "{saved:?}");
    let back = wpm_rs::parse(&std::fs::read(dir.path().join("map/war3map.wpm")).unwrap()).unwrap();
    assert!(back.cells.contains(&8));
}

#[test]
fn the_pathing_made_again_on_save_with_the_paint_over_it() {
    let dir = TestDir::new("session-pathing");
    dir.write("wc3.bni", b"[map]\nroot=map\n");
    dir.write("map/war3map.w3e", &testdir::terrain());
    let mut s = Session::open(dir.path()).unwrap();
    s.draw();
    let down = [0.0, 0.0, -1.0];
    // Painted: no walking around (1, 0.5) cells.
    let paint = crate::edit::Brush { tool: crate::edit::Tool::PathingOn, size: 0.5, strength: 0.0, texture: None, cliff: -1, flags: wpm_rs::NO_WALK, variation: -1, pull: true, again: false, shape: crate::edit::Shape::Circle, mask: Vec::new() };
    // The map had no war3map.wpm: a brush has nothing to paint until a
    // save made one.
    assert!(matches!(s.brush([1.0, 0.5, 9.0], down, &paint, true).last(), Some(ServerMsg::State(st)) if st.message.contains("no war3map.wpm")));
    let raise = crate::edit::Brush { tool: crate::edit::Tool::Raise, size: 2.0, strength: 0.1, texture: None, cliff: -1, flags: 0, variation: -1, pull: true, again: false, shape: crate::edit::Shape::Circle, mask: Vec::new() };
    s.brush([1.0, 0.5, 9.0], down, &raise, true);
    s.stroke_end();
    save(&mut s);
    let made = wpm_rs::parse(&std::fs::read(dir.path().join("map/war3map.wpm")).unwrap()).unwrap();
    assert_eq!((made.width, made.height), (8, 4));
    // Dry land everywhere: "no water" on every cell, nothing forbidden.
    assert!(made.cells.iter().all(|c| *c == wpm_rs::NO_WATER));
    s.brush([1.0, 0.5, 9.0], down, &paint, true);
    s.stroke_end();
    // The terrain changed again, then saved: the paint kept over it.
    s.brush([1.0, 0.5, 9.0], down, &raise, true);
    s.stroke_end();
    save(&mut s);
    let again = wpm_rs::parse(&std::fs::read(dir.path().join("map/war3map.wpm")).unwrap()).unwrap();
    assert!(again.cells.iter().any(|c| c & wpm_rs::NO_WALK != 0) && again.cells.iter().any(|c| c & wpm_rs::NO_WALK == 0));
}

#[test]
fn pathing_replace_export_import_undo_and_save() {
    let dir = TestDir::new("session-pathing-palette");
    dir.write("wc3.bni", b"[map]\nroot=map\n");
    dir.write("map/war3map.w3e", &testdir::terrain());
    let initial = wpm_rs::Pathing { version: 0, width: 8, height: 4, cells: vec![wpm_rs::NO_WATER | wpm_rs::NO_WALK | wpm_rs::BOUNDARY; 32] };
    dir.write("map/war3map.wpm", &initial.to_bytes().unwrap());
    let mut s = Session::open(dir.path()).unwrap();
    s.draw();
    let down = [0.0, 0.0, -1.0];

    // 1x1 Replace at (1.1, 0.6) -> cell (4, 2): clears NO_WALK and 0x80, sets NO_FLY alone.
    let replace = crate::edit::Brush { tool: crate::edit::Tool::PathingReplace, size: 0.25, strength: 0.0, texture: None, cliff: -1, flags: wpm_rs::NO_FLY, variation: -1, pull: true, again: false, shape: crate::edit::Shape::Circle, mask: Vec::new() };
    s.brush([1.1, 0.6, 9.0], down, &replace, true);
    s.stroke_end();
    assert_eq!(s.placed.pathing.as_ref().unwrap().cell(4, 2), Some(wpm_rs::NO_WATER | wpm_rs::NO_FLY));
    assert_eq!(s.placed.pathing.as_ref().unwrap().cell(3, 2), Some(wpm_rs::NO_WATER | wpm_rs::NO_WALK | wpm_rs::BOUNDARY));
    let after_brush = s.placed.pathing.as_ref().unwrap().cells.clone();

    // Exported as a PNG (north up), painted over in the picture, imported back (water kept, 0x80 in step), undone.
    let png_path = dir.path().join("pathing_map.png");
    let exported = s.pathing_export(&png_path.display().to_string());
    assert!(matches!(exported.last(), Some(ServerMsg::State(st)) if st.message.contains("Exported 8 by 4")), "{exported:?}");
    let mut rgba = vec![0u8; 8 * 4 * 4];
    for px in rgba.chunks_exact_mut(4) {
        px[3] = 255;
    }
    rgba[0..4].copy_from_slice(&[0, 0, 255, 255]); // image row 0, x 0 -> cell (0, 3): NO_BUILD
    rgba[4..8].copy_from_slice(&[255, 0, 0, 255]); // image row 0, x 1 -> cell (1, 3): NO_WALK (+ 0x80 on dry land)
    std::fs::write(&png_path, crate::png::encode(8, 4, &rgba)).unwrap();
    let imported = s.pathing_import(&png_path.display().to_string());
    assert!(matches!(&imported[..], [ServerMsg::Overlays(_), ServerMsg::State(st)] if st.message.contains("Imported 8 by 4")), "{imported:?}");
    let now = s.placed.pathing.as_ref().unwrap();
    assert_eq!(now.cell(0, 3), Some(wpm_rs::NO_WATER | wpm_rs::NO_BUILD));
    assert_eq!(now.cell(1, 3), Some(wpm_rs::NO_WATER | wpm_rs::NO_WALK | wpm_rs::BOUNDARY));
    assert_eq!(now.cell(2, 3), Some(wpm_rs::NO_WATER));

    // A `.wpm`'s: its walking, flying, building alone, the map's water and blight kept.
    s.undo(false);
    let wpm_path = dir.path().join("other.wpm");
    std::fs::write(&wpm_path, wpm_rs::Pathing { version: 0, width: 8, height: 4, cells: vec![wpm_rs::NO_WALK | wpm_rs::BLIGHT; 32] }.to_bytes().unwrap()).unwrap();
    s.pathing_import(&wpm_path.display().to_string());
    assert!(s.placed.pathing.as_ref().unwrap().cells.iter().all(|c| *c == wpm_rs::NO_WATER | wpm_rs::NO_WALK | wpm_rs::BOUNDARY));

    // Wrong size refused.
    let wrong = dir.path().join("wrong.png");
    std::fs::write(&wrong, crate::png::encode(4, 4, &vec![0u8; 4 * 4 * 4])).unwrap();
    assert!(matches!(s.pathing_import(&wrong.display().to_string()).last(), Some(ServerMsg::State(st)) if st.message.contains("4 by 4")));

    // Undo import -> back to after_brush; save -> war3map.wpm keeps the brush's paint over made_pathing.
    s.undo(false);
    assert_eq!(s.placed.pathing.as_ref().unwrap().cells, after_brush);
    save(&mut s);
    let saved = wpm_rs::parse(&std::fs::read(dir.path().join("map/war3map.wpm")).unwrap()).unwrap();
    assert_eq!(saved.cell(4, 2), Some(wpm_rs::NO_WATER | wpm_rs::NO_FLY));
}

#[test]
fn a_change_on_disk_taken_in_unless_the_editor_has_its_own() {
    let dir = TestDir::new("session-disk");
    dir.write("wc3.bni", b"[map]\nroot=map\n");
    dir.write("map/war3map.w3e", &testdir::terrain());
    let mut s = Session::open(dir.path()).unwrap();
    s.draw();
    // Regions written by someone else: read again, said.
    let mut regions = w3r_rs::Regions::new();
    regions.regions.push(w3r_rs::Region::new("Outside", 0.0, 0.0, 64.0, 64.0, 0));
    dir.write("map/war3map.w3r", &regions.to_bytes().unwrap());
    let msgs = s.disk_changed(&[dir.path().join("map/war3map.w3r")]);
    assert!(matches!(msgs.last(), Some(ServerMsg::State(st)) if st.message.contains("Read again") && st.message.contains("war3map.w3r")), "{msgs:?}");
    assert_eq!(s.placed.regions.as_ref().unwrap().regions[0].name, "Outside");
    // A change elsewhere: nothing.
    assert!(s.disk_changed(&[dir.path().join("elsewhere.txt")]).is_empty());
    // The editor's own save isn't a change on disk.
    s.region_rename(0, "Ours");
    save(&mut s);
    assert!(s.disk_changed(&[dir.path().join("map/war3map.w3r")]).is_empty());
    // Changed by both: the editor's kept, said.
    s.region_rename(0, "Ours again");
    regions.regions[0].name = "Theirs".into();
    dir.write("map/war3map.w3r", &regions.to_bytes().unwrap());
    let msgs = s.disk_changed(&[dir.path().join("map/war3map.w3r")]);
    assert!(matches!(msgs.last(), Some(ServerMsg::State(st)) if st.message.contains("your changes to it kept")), "{msgs:?}");
    assert_eq!(s.placed.regions.as_ref().unwrap().regions[0].name, "Ours again");
}

#[test]
fn cameras_made_from_the_view_dragged_renamed_deleted_undone_saved_and_in_step_with_their_text() {
    let dir = TestDir::new("session-cameras");
    dir.write("wc3.bni", b"[map]\nroot=map\n");
    dir.write("map/war3map.w3e", &testdir::terrain());
    let mut s = Session::open(dir.path()).unwrap();
    s.draw();
    let ground = crate::placed::terrain_at(s.drawn.as_ref().unwrap(), 2.0, 1.0);
    // The view looking north (horizontal 0) down at -0.977 radians from
    // 10 cells, at (2, 1) cells, a layer over the ground: the corner is
    // at -128, -64.
    let msgs = s.camera_view(-1, [2.0, 1.0, ground + 1.0, 10.0, 0.0, -0.977, 50.0, 0.0]);
    assert!(matches!(&msgs[..], [ServerMsg::Overlays(o), ServerMsg::State(st)] if o.cameras.len() == 1 && o.camera_lines.len() > 0 && st.dirty && st.undo), "{msgs:?}");
    let c = &s.placed.cameras.as_ref().unwrap().cameras[0];
    assert_eq!(c.name, "Camera 001");
    assert_eq!([c.target_x, c.target_y, c.z_offset, c.distance, c.rotation, c.field_of_view], [128.0, 64.0, 128.0, 1280.0, 90.0, 50.0]);
    assert_eq!(c.angle_of_attack, 304.02);
    // Drawn where the view was: its eye up and to the south of its target.
    let o = s.overlays.as_ref().unwrap();
    let cam = &o.cameras[0];
    assert!((cam.target[0] - 2.0).abs() < 1e-4 && (cam.target[1] - 1.0).abs() < 1e-4);
    assert!(cam.eye[1] < cam.target[1] && cam.eye[2] > cam.target[2]);
    assert_eq!(cam.view, [90.0, 304.02, 1280.0, 50.0, 128.0, 0.0]);
    s.camera_view(-1, [3.0, 1.0, ground, 10.0, std::f32::consts::FRAC_PI_2, -0.5, 70.0, -0.1]);
    let c = &s.placed.cameras.as_ref().unwrap().cameras[1];
    assert_eq!((c.name.as_str(), c.rotation, c.roll), ("Camera 002", 0.0, 354.27));
    // The second set to another view: east (horizontal -π/2 looks west).
    s.camera_view(1, [3.0, 1.0, ground, 5.0, -std::f32::consts::FRAC_PI_2, -0.5, 70.0, 0.0]);
    let c = &s.placed.cameras.as_ref().unwrap().cameras[1];
    assert_eq!((c.name.as_str(), c.rotation, c.distance, c.roll), ("Camera 002", 180.0, 640.0, 0.0));
    // The first's target dragged to (1, 0.5) cells, its height kept.
    let down = [0.0, 0.0, -1.0];
    s.camera_drag(true, 0, [1.0, 0.5, 9.0], down);
    s.camera_drag(false, 0, [1.5, 0.5, 9.0], down);
    s.stroke_end();
    let c = &s.placed.cameras.as_ref().unwrap().cameras[0];
    assert_eq!([c.target_x, c.target_y, c.z_offset], [64.0, 0.0, 128.0]);
    s.undo(false);
    assert_eq!(s.placed.cameras.as_ref().unwrap().cameras[0].target_x, 128.0);
    s.camera_set(0, "field_of_view", 60.0);
    assert_eq!(s.placed.cameras.as_ref().unwrap().cameras[0].field_of_view, 60.0);
    assert_eq!(s.overlays.as_ref().unwrap().cameras[0].view[3], 60.0);
    assert!(matches!(s.camera_set(0, "field_of_view", 200.0).last(), Some(ServerMsg::State(st)) if st.message.contains("field of view can't be 200")));
    assert!(matches!(s.camera_set(0, "distance", 0.0).last(), Some(ServerMsg::State(st)) if st.message.contains("distance can't be 0")));
    assert!(matches!(s.camera_set(0, "nothing", 1.0).last(), Some(ServerMsg::State(st)) if st.message.contains("no nothing")));
    s.undo(false);
    assert_eq!(s.placed.cameras.as_ref().unwrap().cameras[0].field_of_view, 50.0);
    s.camera_rename(0, "Intro");
    assert!(matches!(s.camera_rename(0, " ").last(), Some(ServerMsg::State(st)) if st.message.contains("needs a name")));
    s.camera_delete(1);
    assert_eq!(s.placed.cameras.as_ref().unwrap().cameras.len(), 1);
    assert!(matches!(s.camera_delete(5).last(), Some(ServerMsg::State(st)) if st.message.contains("no camera")));
    s.undo(false);
    assert_eq!(s.placed.cameras.as_ref().unwrap().cameras.len(), 2);
    // Saved: a new war3map.w3c, 1.27a's layout (no war3map.w3i).
    let saved = save(&mut s);
    assert!(matches!(&saved[..], [ServerMsg::State(st)] if st.message.contains("war3map.w3c")), "{saved:?}");
    let back = w3c_rs::parse(&std::fs::read(dir.path().join("map/war3map.w3c")).unwrap(), w3c_rs::Layout::default()).unwrap();
    assert_eq!(back.cameras, s.placed.cameras.as_ref().unwrap().cameras);
    assert_eq!(back.cameras[0].name, "Intro");
    // Its text form: typed, taken in; the editor's change given to it.
    let path = dir.path().join("map/war3map.w3c").display().to_string();
    assert!(s.follow().iter().any(|(n, p)| n == "war3map.w3c" && *p == path));
    let text = String::from_utf8(wc3_server::cameras::convert(wc3_server::objects::TO_TEXT, &path, &back.to_bytes().unwrap()).unwrap()).unwrap();
    assert!(s.text_changed(&path, &text).is_empty());
    let typed = text.replace("[Intro]", "[Typed]");
    assert_ne!(typed, text);
    let msgs = s.text_changed(&path, &typed);
    assert!(matches!(&msgs[..], [ServerMsg::Overlays(o), .., ServerMsg::State(st)] if o.cameras[0].name == "Typed" && st.undo), "{msgs:?}");
    s.camera_rename(1, "Outro");
    let out = s.sync_docs();
    assert!(matches!(&out[..], [ServerMsg::TextOut { text, .. }] if text.contains("[Outro]")), "{out:?}");
    assert!(!s.edits.dirty.cameras);
    // Set to a view looking at the ground: its height kept (a cell over
    // it), from the view's eye along its direction, nearer.
    let height = s.placed.cameras.as_ref().unwrap().cameras[0].z_offset;
    assert_eq!(height, 128.0);
    let (v, hz, d) = (-0.977f32, 0.3f32, 10.0f32);
    let dir = [v.cos() * hz.sin(), v.cos() * hz.cos(), v.sin()];
    let ground = crate::placed::terrain_at(s.drawn.as_ref().unwrap(), 2.0, 1.0);
    let eye = [2.0 - dir[0] * d, 1.0 - dir[1] * d, ground - dir[2] * d];
    s.camera_view(0, [2.0, 1.0, ground, d, hz, v, 70.0, 0.0]);
    let c = &s.placed.cameras.as_ref().unwrap().cameras[0];
    assert_eq!(c.z_offset, 128.0);
    assert!(c.distance < d * 128.0, "{}", c.distance);
    let cam = &s.overlays.as_ref().unwrap().cameras[0];
    assert!((0..3).all(|k| (cam.eye[k] - eye[k]).abs() < 0.01), "{:?} {eye:?}", cam.eye);
    let over = cam.target[2] - crate::placed::terrain_at(s.drawn.as_ref().unwrap(), cam.target[0], cam.target[1]);
    assert!((over - 1.0).abs() < 0.01, "{over}");
    // Off the map before the line is at its height: the view's target, said.
    let msgs = s.camera_view(0, [2.0, 1.0, ground, d, hz, 0.3, 70.0, 0.0]);
    assert!(matches!(msgs.last(), Some(ServerMsg::State(st)) if st.message.contains("never looks")), "{msgs:?}");
    assert_eq!(s.placed.cameras.as_ref().unwrap().cameras[0].z_offset, 0.0);
}

#[test]
fn a_text_form_open_follows_the_editor_and_the_editor_it() {
    let dir = TestDir::new("session-text");
    dir.write("wc3.bni", b"[map]\nroot=map\n");
    dir.write("map/war3map.w3e", &testdir::terrain());
    let mut regions = w3r_rs::Regions::new();
    regions.regions.push(w3r_rs::Region::new("A", 0.0, 0.0, 64.0, 64.0, 0));
    dir.write("map/war3map.w3r", &regions.to_bytes().unwrap());
    let mut s = Session::open(dir.path()).unwrap();
    s.draw();
    let path = dir.path().join("map/war3map.w3r").display().to_string();
    let text = String::from_utf8(wc3_server::regions::convert(wc3_server::objects::TO_TEXT, &path, &regions.to_bytes().unwrap()).unwrap()).unwrap();
    // Opened as it is: nothing to take in.
    assert!(s.text_changed(&path, &text).is_empty());
    // Typed in it: taken in (an undo), the editor not the one with it unsaved.
    let typed = text.replace("[A]", "[Typed]");
    assert_ne!(typed, text);
    let msgs = s.text_changed(&path, &typed);
    assert!(matches!(msgs.last(), Some(ServerMsg::State(st)) if !st.dirty && st.undo), "{msgs:?}");
    assert_eq!(s.placed.regions.as_ref().unwrap().regions[0].name, "Typed");
    // An error in it: said, nothing taken.
    let msgs = s.text_changed(&path, &typed.replace("left=0", "left=what"));
    assert!(matches!(msgs.last(), Some(ServerMsg::State(st)) if st.message.contains("line")), "{msgs:?}");
    assert_eq!(s.placed.regions.as_ref().unwrap().regions[0].name, "Typed");
    s.text_changed(&path, &typed);
    // Changed in the editor: given to the document; it's the document's to save.
    s.region_rename(0, "Renamed");
    let out = s.sync_docs();
    assert!(matches!(&out[..], [ServerMsg::TextOut { path: p, text }] if *p == path && text.contains("Renamed")), "{out:?}");
    assert!(!s.edits.dirty.regions);
    // Its echo: nothing.
    let ServerMsg::TextOut { text: given, .. } = &out[0] else { unreachable!() };
    assert!(s.text_changed(&path, given).is_empty());
    // Save: VS Code saves it.
    s.edits.dirty.regions = true;
    let saved = save(&mut s);
    assert!(saved.iter().any(|m| matches!(m, ServerMsg::SaveDocs(p) if p == &vec![path.clone()])), "{saved:?}");
    // Closed: the editor's own again.
    s.text_closed(&path);
    s.region_rename(0, "Mine");
    assert!(s.sync_docs().is_empty() && s.edits.dirty.regions);
}

#[test]
fn the_light_the_shadows_and_the_fog_of_the_map() {
    let dir = TestDir::new("session-light");
    dir.write("wc3.bni", b"[map]\nroot=map\n[build]\nkeep=war3map.shd\n");
    dir.write("map/war3map.w3e", &testdir::terrain());
    // Its info: the fog on (0x2000), blue, green, red, alpha as stored.
    let mut info = w3i_rs::parse(&testdir::info()).unwrap();
    info.flags |= 0x2000;
    info.fog = w3i_rs::Fog { style: 1, start_z: 1000.0, end_z: 3000.0, density: 0.5, color: [10, 20, 30, 255] };
    dir.write("map/war3map.w3i", &info.to_bytes().unwrap());
    // A shadow on the first cell, the map's own: kept.
    let mut shd = vec![0u8; 8 * 4];
    shd[0] = 255;
    dir.write("map/war3map.shd", &shd);
    let mut s = Session::open(dir.path()).unwrap();
    let l = s.light();
    assert_eq!(l.fog, Some((1, 1000.0, 3000.0, 0.5, [30, 20, 10, 255])));
    assert_eq!((l.shadows.width, l.shadows.height, l.shadows.data[0], l.shadows.data[1]), (8, 4, 255, 0));
}

/// The water's colours by the map's own colour when its info has it on
/// (0x10000); the view told at once of a change, and of its undo.
#[test]
fn the_water_tinted_as_the_map_says() {
    let dir = TestDir::new("session-water");
    dir.write("wc3.bni", b"[map]\nroot=map\n");
    dir.write("map/war3map.w3e", &testdir::terrain());
    let mut info = w3i_rs::parse(&testdir::info()).unwrap();
    info.water_color = [10, 20, 255, 255];
    info.flags &= !0x1_0000;
    dir.write("map/war3map.w3i", &info.to_bytes().unwrap());
    let mut s = Session::open(dir.path()).unwrap();
    s.tileset.water = Some(crate::tileset::Water { height: 0.0, texture: String::new(), count: 0, rate: 1.0, colors: [[255, 100, 50, 200]; 4], average: None, impassable: false });
    s.draw();
    assert_eq!(s.water().colors[0], [255, 100, 50, 200]);
    let told = |msgs: &[ServerMsg]| msgs.iter().find_map(|m| if let ServerMsg::Water(w) = m { Some(w.colors[3]) } else { None });
    let on = (info.flags | 0x1_0000).to_string();
    assert_eq!(told(&s.info_set("flags", &on)), Some([10, 7, 50, 200]));
    assert_eq!(told(&s.info_set("author", "Someone")), None);
    let fogged = s.info_set("light_tileset", "N");
    assert!(fogged.iter().any(|m| matches!(m, ServerMsg::Light(_))) && told(&fogged).is_none());
    s.undo(false);
    s.undo(false);
    assert_eq!(told(&s.undo(false)), Some([255, 100, 50, 200]));
}

/// A terrain of 32 by 32 cells, Lordaeron's dirt.
fn terrain_32() -> Vec<u8> {
    let mut t = w3e_rs::parse(&testdir::terrain()).unwrap();
    t.width = 33;
    t.height = 33;
    t.points = vec![t.points[0]; 33 * 33];
    t.to_bytes().unwrap()
}

#[test]
fn the_map_resized_its_tiles_set_and_undone_saved_with_its_info_and_shadows() {
    let dir = TestDir::new("session-resize");
    dir.write("wc3.bni", b"[map]\nroot=map\n[build]\nkeep=war3map.shd\n");
    dir.write("map/war3map.w3e", &terrain_32());
    let mut info = w3i_rs::parse(&testdir::info()).unwrap();
    info.camera_complements = [2, 2, 2, 2];
    dir.write("map/war3map.w3i", &info.to_bytes().unwrap());
    dir.write("map/war3map.shd", &vec![255u8; 128 * 128]);
    let mut cams = w3c_rs::Cameras::new(w3c_rs::Layout::Classic);
    cams.cameras = vec![w3c_rs::Camera::new("Kept", 0.0, 0.0), w3c_rs::Camera::new("Cut", 3000.0, 0.0)];
    dir.write("map/war3map.w3c", &cams.to_bytes().unwrap());
    dir.write("map/TerrainArt/Terrain.slk", &testdir::slk(&[&["tileID", "dir", "file"], &["Ldrt", "T", "Dirt"], &["Lgrs", "T", "Grass"]]));
    dir.write("map/TerrainArt/CliffTypes.slk", &testdir::slk(&[&["cliffID", "groundTile"], &["CLdi", "Ldrt"], &["CLgr", "Lgrs"]]));
    let mut s = Session::open(dir.path()).unwrap();
    s.draw();
    assert_eq!(s.overlays().cameras.len(), 2);
    let settings = s.map_settings();
    assert_eq!((settings.width, settings.margins, settings.map_tiles.clone(), settings.max_tiles), (33, [2, 2, 2, 2], vec!["Ldrt".to_string()], 16));
    assert_eq!(settings.tiles.iter().map(|t| (t.id.as_str(), t.cliff)).collect::<Vec<_>>(), [("Ldrt", true), ("Lgrs", true)]);

    // Bigger on the left: all of it again, the margins grown.
    let msgs = s.resize(crate::resize::Sides { left: 8, ..Default::default() }, None);
    assert!(matches!(&msgs[0], ServerMsg::Map(m) if m.width == 41), "{:?}", &msgs[0]);
    assert!(matches!(msgs.last(), Some(ServerMsg::State(st)) if st.dirty && !st.undo && st.message.contains("40 by 32")));
    assert!(msgs.iter().any(|m| matches!(m, ServerMsg::MapSettings(m) if m.margins == [10, 2, 2, 2])));
    assert!(msgs.iter().any(|m| matches!(m, ServerMsg::Light(l) if l.shadows.width == 160 && l.shadows.data[0] == 0 && l.shadows.data[40] == 255)));

    // Grass added, dirt's points to it, then undone and done again.
    s.set_tiles(&["Lgrs".to_string(), "Ldrt".to_string()], &[0], b'L');
    assert_eq!(s.terrain.ground.len(), 2);
    assert_eq!(s.terrain.cliffs.len(), 2);
    s.undo(false);
    assert_eq!(s.terrain.ground.len(), 1);
    s.undo(true);
    let saved = save(&mut s);
    assert!(matches!(saved.last(), Some(ServerMsg::State(st)) if !st.dirty && st.message.contains("war3map.w3i") && st.message.contains("war3map.shd")), "{saved:?}");
    let t = w3e_rs::parse(&std::fs::read(dir.path().join("map/war3map.w3e")).unwrap()).unwrap();
    assert_eq!((t.width, t.offset_x, t.ground.len()), (41, -128.0 - 8.0 * 128.0, 2));
    let i = w3i_rs::parse(&std::fs::read(dir.path().join("map/war3map.w3i")).unwrap()).unwrap();
    assert_eq!(i.camera_complements, [10, 2, 2, 2]);
    assert_eq!(std::fs::read(dir.path().join("map/war3map.shd")).unwrap().len(), 160 * 128);
    assert_eq!(wpm_rs::parse(&std::fs::read(dir.path().join("map/war3map.wpm")).unwrap()).unwrap().width, 160);
    // The tile pather: grass (where it lies: everywhere) unwalkable,
    // undone.
    let msgs = s.tile_pathing(0, wpm_rs::NO_WALK);
    assert!(matches!(msgs.last(), Some(ServerMsg::State(st)) if st.undo && st.message.contains("Lgrs")), "{msgs:?}");
    let p = s.placed.pathing.as_ref().unwrap();
    assert!(p.cells.iter().all(|c| c & wpm_rs::NO_WALK != 0 || c & wpm_rs::NO_FLY != 0));
    s.undo(false);
    assert!(s.placed.pathing.as_ref().unwrap().cells.iter().any(|c| c & wpm_rs::NO_WALK == 0));
    // Cut on the right (to x 2944): the camera looking past it removed,
    // the other kept; saved.
    let msgs = s.resize(crate::resize::Sides { right: -8, ..Default::default() }, None);
    assert!(matches!(msgs.last(), Some(ServerMsg::State(st)) if st.message.contains("1 cameras")), "{msgs:?}");
    assert_eq!(s.overlays().cameras.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["Kept"]);
    let saved = save(&mut s);
    assert!(matches!(saved.last(), Some(ServerMsg::State(st)) if st.message.contains("war3map.w3c")), "{saved:?}");
    let c = w3c_rs::parse_any(&std::fs::read(dir.path().join("map/war3map.w3c")).unwrap()).unwrap();
    assert_eq!(c.cameras.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["Kept"]);
    // Too small: refused, nothing changed.
    let msgs = s.resize(crate::resize::Sides { right: -20, ..Default::default() }, None);
    assert!(matches!(&msgs[..], [ServerMsg::State(st)] if st.message.contains("32 to 480")));
}

#[test]
fn the_terrains_text_form_its_header_in_step_its_points_saved_by_the_editor() {
    let dir = TestDir::new("session-w3e-text");
    dir.write("wc3.bni", b"[map]\nroot=map\n");
    dir.write("map/war3map.w3e", &testdir::terrain());
    dir.write("map/TerrainArt/Terrain.slk", &testdir::slk(&[&["tileID", "dir", "file"], &["Ldrt", "T", "Dirt"], &["Lgrs", "T", "Grass"]]));
    let mut s = Session::open(dir.path()).unwrap();
    s.draw();
    assert!(s.follow().iter().any(|(n, _)| n == "war3map.w3e"));
    let path = dir.path().join("map/war3map.w3e").display().to_string();
    let text = w3e_rs::text::to_text(&s.terrain);
    // Opened as it is: nothing to take in.
    assert!(s.text_changed(&path, &text).is_empty());
    // A tile added and the corner moved, typed: taken in, drawn again,
    // undone as one.
    let typed = text.replace("ground=Ldrt", "ground=Ldrt,Lgrs").replace("offset_x=-128", "offset_x=-256");
    assert_ne!(typed, text);
    let msgs = s.text_changed(&path, &typed);
    assert!(matches!(&msgs[0], ServerMsg::Map(_)), "{msgs:?}");
    assert!(matches!(msgs.last(), Some(ServerMsg::State(st)) if st.undo && st.dirty), "{msgs:?}");
    assert_eq!((s.terrain.ground.len(), s.terrain.offset_x), (2, -256.0));
    // Another size: the points don't allow it; said, nothing taken.
    let msgs = s.text_changed(&path, &typed.replace("width=3", "width=9"));
    assert!(matches!(msgs.last(), Some(ServerMsg::State(st)) if st.message.contains("width")), "{msgs:?}");
    assert_eq!(s.terrain.width, 3);
    s.text_changed(&path, &typed);
    // Undone in the editor: given to the document; the points still the
    // editor's to save.
    s.undo(false);
    let out = s.sync_docs();
    assert!(matches!(&out[..], [ServerMsg::TextOut { text, .. }] if text.contains("offset_x=-128")), "{out:?}");
    assert!(s.edits.dirty.terrain);
    let saved = save(&mut s);
    assert!(matches!(saved.last(), Some(ServerMsg::State(st)) if st.message.contains("war3map.w3e")), "{saved:?}");
    assert!(saved.iter().any(|m| matches!(m, ServerMsg::SaveDocs(p) if p == &vec![path.clone()])), "{saved:?}");
}

#[test]
fn a_things_fields_said_set_in_their_ranges_undone_and_saved() {
    let dir = TestDir::new("session-thing-fields");
    dir.write("wc3.bni", b"[map]\nroot=map\n");
    dir.write("map/war3map.w3e", &testdir::terrain());
    dir.write("map/Doodads/Doodads.slk", &testdir::slk(&[&["doodID", "file", "numVar"], &["LTrc", "Doodads\\Rock", "3"]]));
    dir.write("map/Units/DestructableData.slk", &testdir::slk(&[&["DestructableID", "file", "numVar"], &["LTbr", "Doodads\\Barrel", "1"]]));
    dir.write("map/Units/UnitData.slk", &testdir::slk(&[&["unitID", "file"], &["hfoo", "Units\\Footman"], &["Hpal", "Units\\Paladin"], &["ngol", "Buildings\\GoldMine"]]));
    dir.write("map/Units/UnitAbilities.slk", &testdir::slk(&[&["unitAbilID", "abilList"], &["ngol", "Agld,Abgm"]]));
    dir.write("map/Units/ItemData.slk", &testdir::slk(&[&["itemID", "file"], &["ratc", "Objects\\Claws"]]));
    let mut s = Session::open(dir.path()).unwrap();
    s.draw();
    let down = [0.0, 0.0, -1.0];
    s.place_step(true, Meet::Blocked, 0, "LTrc", 0, Default::default(), &Default::default(), [1.0, 0.5, 10.0], down);
    s.place_step(true, Meet::Blocked, 1, "LTbr", 0, Default::default(), &Default::default(), [2.0, 0.5, 10.0], down);
    for id in ["hfoo", "Hpal", "ngol"] {
        s.place_step(true, Meet::Blocked, 2, id, 3, Default::default(), &Default::default(), [1.0, 0.5, 10.0], down);
    }
    s.place_step(true, Meet::Blocked, 3, "ratc", 0, Default::default(), &Default::default(), [1.0, 0.5, 10.0], down);
    let names = |s: &Session, file, index| s.thing(file, index).fields.into_iter().map(|(n, _)| n).collect::<Vec<_>>().join(" ");
    let value = |s: &Session, file, index, name: &str| s.thing(file, index).fields.into_iter().find(|(n, _)| n == name).map(|(_, v)| v);
    let common = "x y facing";
    assert_eq!(names(&s, 0, 0), "x y z fixed_z facing scale_x scale_y scale_z variation state");
    assert_eq!(names(&s, 0, 1), "x y z fixed_z facing scale variation state life item_table");
    assert_eq!(names(&s, 1, 0), format!("{common} player hp mana target_acquisition color item_table"));
    assert_eq!(names(&s, 1, 1), format!("{common} player hp mana target_acquisition color item_table level strength agility intelligence"));
    assert_eq!(names(&s, 1, 2), format!("{common} player hp mana target_acquisition color item_table gold"));
    assert_eq!(names(&s, 1, 3), common);
    assert!(s.thing(1, 9).fields.is_empty());
    assert_eq!((value(&s, 1, 0, "facing"), value(&s, 1, 0, "player"), value(&s, 1, 0, "hp")), (Some(270.0), Some(3.0), Some(-1.0)));
    assert_eq!(value(&s, 1, 2, "gold"), Some(12500.0));
    // Set, an undo each; out of its range, or one it hasn't, said and not set.
    let said = |msgs: Vec<ServerMsg>| match msgs.last() {
        Some(ServerMsg::State(st)) => st.message.clone(),
        m => panic!("{m:?}"),
    };
    assert_eq!(said(s.thing_set(&[(0, 0)], "variation", 2.0)), "");
    assert!(said(s.thing_set(&[(0, 0)], "variation", 3.0)).contains("variation can't be 3"));
    assert!(said(s.thing_set(&[(0, 0)], "life", 50.0)).contains("has no life"));
    assert_eq!(said(s.thing_set(&[(0, 1)], "life", 40.0)), "");
    assert!(said(s.thing_set(&[(0, 1)], "life", 140.0)).contains("can't be 140"));
    assert_eq!(said(s.thing_set(&[(0, 0)], "scale_z", 2.5)), "");
    assert!(said(s.thing_set(&[(0, 0)], "scale_x", 0.0)).contains("can't be 0"));
    assert_eq!(said(s.thing_set(&[(0, 1)], "scale", 1.5)), "");
    assert_eq!(s.placed.doodads.as_ref().unwrap().doodads[1].placement.scale, [1.5; 3]);
    assert!(said(s.thing_set(&[(1, 0)], "scale", 2.0)).contains("has no scale"));
    assert!(said(s.thing_set(&[(0, 1)], "scale_z", 2.0)).contains("has no scale z"), "a destructable has one");
    assert_eq!(said(s.thing_set(&[(1, 1)], "facing", 90.0)), "");
    assert_eq!(said(s.thing_set(&[(1, 1)], "level", 5.0)), "");
    assert_eq!(said(s.thing_set(&[(1, 1)], "strength", 30.0)), "");
    assert_eq!(said(s.thing_set(&[(1, 0)], "hp", 50.0)), "");
    assert!(said(s.thing_set(&[(1, 0)], "hp", 0.0)).contains("can't be 0"));
    assert_eq!(said(s.thing_set(&[(1, 0)], "player", 12.0)), "");
    assert_eq!(said(s.thing_set(&[(1, 2)], "gold", 30000.0)), "");
    assert!(said(s.thing_set(&[(1, 3)], "player", 1.0)).contains("has no player"));
    let u = &s.placed.units.as_ref().unwrap().units;
    assert!((u[1].placement.angle - std::f32::consts::FRAC_PI_2).abs() < 1e-5);
    assert_eq!((u[1].level, u[1].stats, u[0].hp, u[0].player, u[2].gold), (5, [30, 0, 0], 50, 12, 30000));
    let d = &s.placed.doodads.as_ref().unwrap().doodads;
    assert_eq!((d[0].placement.variation, d[0].placement.scale, d[1].life), (2, [1.0, 1.0, 2.5], 40));
    // The gold mine's, then the owner's undone.
    s.undo(false);
    s.undo(false);
    let u = &s.placed.units.as_ref().unwrap().units;
    assert_eq!((u[0].player, u[2].gold), (3, 12500));
    save(&mut s);
    let back = doo_rs::parse_units_any(&std::fs::read(dir.path().join("map/war3mapUnits.doo")).unwrap()).unwrap();
    assert_eq!((back.units[1].level, back.units[0].hp, back.units[0].player), (5, 50, 3));
    // Its lists as text: a hero's inventory, abilities, drops; a
    // destructable's drops; read back, or said.
    let texts = |s: &Session, file, index| s.thing(file, index).texts.into_iter().filter(|(n, _)| n != "said").map(|(n, v)| format!("{n}={v}")).collect::<Vec<_>>().join(" ");
    assert_eq!(texts(&s, 1, 1), "items=,,,,, abilities= drops= script_name=gg_unit_Hpal_0001 type=Hpal type_list=units");
    assert_eq!(s.thing(1, 1).texts.last().unwrap().1, "Hpal (Hpal) · Player 4 · (0, 0, 0) · war3mapUnits.doo #1");
    assert_eq!(texts(&s, 1, 0), "abilities= drops= script_name=gg_unit_hfoo_0000 type=hfoo type_list=units");
    assert_eq!(texts(&s, 0, 1), "drops= script_name=gg_dest_LTbr_0001 type=LTbr type_list=destructables");
    assert_eq!(texts(&s, 0, 0), "type=LTrc type_list=doodads", "a doodad: its type alone");
    assert_eq!(texts(&s, 1, 3), "script_name=gg_item_ratc_0003 type=ratc type_list=items", "an item: its name and type alone");
    assert_eq!(said(s.thing_set_text(&[(1, 1)], "items", "ratc,,ckng")), "");
    assert_eq!(said(s.thing_set_text(&[(1, 1)], "abilities", "AHhb:2:0,AHds:1:1")), "");
    assert_eq!(said(s.thing_set_text(&[(1, 0)], "drops", "ratc:50,ckng:50;sreg:100")), "");
    assert_eq!(said(s.thing_set_text(&[(0, 1)], "drops", "ratc:25")), "");
    assert!(said(s.thing_set_text(&[(1, 0)], "drops", "ratc:60,ckng:50")).contains("110%, over 100"));
    assert!(said(s.thing_set_text(&[(1, 1)], "abilities", "AHhb:0")).contains("a level from 1"));
    assert!(said(s.thing_set_text(&[(1, 1)], "items", "toolong")).contains("isn't an id"));
    assert!(said(s.thing_set_text(&[(1, 0)], "items", "ratc")).contains("has no items"));
    assert_eq!(texts(&s, 1, 1), "items=ratc,,ckng,,, abilities=AHhb:2:0,AHds:1:1 drops= script_name=gg_unit_Hpal_0001 type=Hpal type_list=units");
    assert_eq!(texts(&s, 1, 0), "abilities= drops=ratc:50,ckng:50;sreg:100 script_name=gg_unit_hfoo_0000 type=hfoo type_list=units");
    assert_eq!(texts(&s, 0, 1), "drops=ratc:25 script_name=gg_dest_LTbr_0001 type=LTbr type_list=destructables");
    s.undo(false);
    assert_eq!(texts(&s, 0, 1), "drops= script_name=gg_dest_LTbr_0001 type=LTbr type_list=destructables");
    // A random unit and a random item: how they're random.
    s.place_step(true, Meet::Blocked, 2, "uDNR", 0, Default::default(), &Default::default(), [1.0, 0.5, 10.0], down);
    s.place_step(true, Meet::Blocked, 3, "iDNR", 0, Default::default(), &Default::default(), [1.0, 0.5, 10.0], down);
    assert_eq!(texts(&s, 1, 4), "random=any:0 random_groups= drops= script_name=gg_unit_uDNR_0004");
    assert_eq!(texts(&s, 1, 5), "random=any:0:0 script_name=gg_item_iDNR_0005");
    assert_eq!(said(s.thing_set_text(&[(1, 4)], "random", "table:hfoo:50,hkni:50")), "");
    assert!(said(s.thing_set_text(&[(1, 4)], "random", "group:0:0")).contains("no random group 0"));
    assert!(said(s.thing_set_text(&[(1, 4)], "random", "table:hfoo:60,hkni:50")).contains("over 100"));
    assert!(said(s.thing_set_text(&[(1, 4)], "random", "some")).contains("any, group or table"));
    assert_eq!(said(s.thing_set_text(&[(1, 5)], "random", "any:3:2")), "");
    assert!(said(s.thing_set_text(&[(1, 5)], "random", "any:3:9")).contains("class 0 to 7"));
    assert_eq!(texts(&s, 1, 4), "random=table:hfoo:50,hkni:50 random_groups= drops= script_name=gg_unit_uDNR_0004");
    assert_eq!(texts(&s, 1, 5), "random=any:3:2 script_name=gg_item_iDNR_0005");
    save(&mut s);
    let back = doo_rs::parse_units_any(&std::fs::read(dir.path().join("map/war3mapUnits.doo")).unwrap()).unwrap();
    assert_eq!(back.units[5].random, doo_rs::Random::Any { level: 3, class: 2 });
}

#[test]
fn sounds_made_set_in_their_ranges_deleted_undone_saved_played_and_in_step_with_their_text() {
    let dir = TestDir::new("session-sounds");
    dir.write("wc3.bni", b"[map]\nroot=map\n");
    dir.write("map/war3map.w3e", &testdir::terrain());
    dir.write("map/Sound/Rain.wav", b"RIFF....WAVE");
    let mut s = Session::open(dir.path()).unwrap();
    let drawn = s.draw();
    assert!(drawn.iter().any(|m| matches!(m, ServerMsg::Sounds(l) if l.is_empty())), "the page told: none");
    let said = |msgs: &[ServerMsg]| match msgs.last() {
        Some(ServerMsg::State(st)) => st.message.clone(),
        m => panic!("{m:?}"),
    };
    let sounds = |s: &Session| s.placed.sounds.as_ref().map(|n| n.sounds.clone()).unwrap_or_default();
    // Made: named after the file, a second one numbered.
    let msgs = s.sound_new("Sound/Rain.wav");
    assert!(matches!(&msgs[0], ServerMsg::Sounds(l) if l.len() == 1) && said(&msgs).is_empty(), "{msgs:?}");
    s.sound_new("Sound\\Rain.wav");
    assert!(said(&s.sound_new("Sound\\Thunder.wav")).contains("isn't in the game's files"));
    let names: Vec<String> = sounds(&s).iter().map(|n| n.name.clone()).collect();
    assert_eq!(names, ["gg_snd_Rain", "gg_snd_Rain_2", "gg_snd_Thunder"]);
    assert_eq!(sounds(&s)[0].file, "Sound\\Rain.wav");
    // Set: in range, or said and not set.
    assert_eq!(said(&s.sound_set(0, "volume", "100")), "");
    assert!(said(&s.sound_set(0, "volume", "128")).contains("volume can't be"));
    assert!(said(&s.sound_set(0, "volume", "1.5")).contains("volume can't be"));
    assert_eq!(said(&s.sound_set(0, "pitch", "1.25")), "");
    assert_eq!(said(&s.sound_set(0, "channel", "10")), "");
    assert!(said(&s.sound_set(0, "channel", "15")).contains("channel can't be"));
    assert_eq!(said(&s.sound_set(0, "flags", &(w3s_rs::LOOPING | w3s_rs::SOUND_3D).to_string())), "");
    assert_eq!(said(&s.sound_set(0, "min_distance", "600")), "");
    assert_eq!(said(&s.sound_set(0, "min_distance", "")), "");
    assert!(said(&s.sound_set(0, "name", "gg_snd_Rain_2")).contains("Another sound"));
    assert!(said(&s.sound_set(0, "name", "Rain")).contains("gg_snd_"));
    assert_eq!(said(&s.sound_set(0, "name", "gg_snd_Storm")), "");
    let rain = &sounds(&s)[0];
    assert_eq!((rain.name.as_str(), rain.volume, rain.pitch, rain.channel, rain.flags), ("gg_snd_Storm", 100, 1.25, 10, w3s_rs::LOOPING | w3s_rs::SOUND_3D));
    assert_eq!(rain.min_distance, w3s_rs::DEFAULT_REAL);
    // Deleted, undone; the name's set undone.
    s.sound_delete(1);
    assert_eq!(sounds(&s).len(), 2);
    let undone = s.undo(false);
    assert!(matches!(&undone[0], ServerMsg::Sounds(l) if l.len() == 3));
    s.undo(false);
    assert_eq!(sounds(&s)[0].name, "gg_snd_Rain");
    s.undo(true);
    // The sound files to pick from: the map's (a root folder's) and the ones to be imported.
    assert_eq!(s.sound_files(), [("Sound\\Rain.wav".to_string(), true)]);
    // Played: the file's bytes, or why not.
    assert!(matches!(s.sound_data("Sound\\Rain.wav"), ServerMsg::SoundData { bytes, error, .. } if bytes == b"RIFF....WAVE" && error.is_empty()));
    assert!(matches!(s.sound_data("Sound\\Thunder.wav"), ServerMsg::SoundData { bytes, error, .. } if bytes.is_empty() && error.contains("isn't")));
    // Saved into the root.
    let saved = save(&mut s);
    assert!(said(&saved).contains("war3map.w3s"), "{saved:?}");
    let back = w3s_rs::parse(&std::fs::read(dir.path().join("map/war3map.w3s")).unwrap()).unwrap();
    assert_eq!(back.sounds, sounds(&s));
    // Its text form: the editor's change goes to it, typed in it the editor follows.
    let path = dir.path().join("map/war3map.w3s").display().to_string();
    let text = s.piece_text("war3map.w3s", &path).unwrap();
    assert!(text.contains("[gg_snd_Storm]"), "{text}");
    s.text_changed(&path, &text);
    s.sound_set(0, "volume", "50");
    let out = s.sync_docs();
    assert!(matches!(&out[..], [ServerMsg::TextOut { text, .. }] if text.contains("volume=50")), "{out:?}");
    let typed = s.piece_text("war3map.w3s", &path).unwrap().replace("[gg_snd_Storm]", "[gg_snd_Typed]");
    let msgs = s.text_changed(&path, &typed);
    assert!(matches!(&msgs[0], ServerMsg::Sounds(l) if l[0].name == "gg_snd_Typed"), "{msgs:?}");
}

#[test]
fn objects_listed_their_fields_set_reset_made_deleted_undone_saved_and_in_step_with_their_text() {
    let dir = TestDir::new("session-objects");
    dir.write("wc3.bni", b"[map]\nroot=map\n");
    dir.write("map/war3map.w3e", &testdir::terrain());
    dir.write(
        "map/Units/UnitMetaData.slk",
        &testdir::slk(&[
            &["ID", "field", "slk", "type", "minVal", "maxVal", "category", "useItem", "useUnit", "useHero", "useBuilding"],
            &["uhpm", "HP", "UnitBalance", "int", "1", "100000", "stats", "0", "1", "1", "1"],
            &["unam", "Name", "Profile", "string", "", "", "text", "1", "1", "1", "1"],
            &["umvs", "spd", "UnitBalance", "unreal", "0", "522", "move", "0", "1", "1", "0"],
            &["ustr", "STR", "UnitBalance", "int", "0", "100", "stats", "0", "0", "1", "0"],
            &["ubdg", "isbldg", "UnitData", "bool", "", "", "stats", "0", "1", "1", "1"],
            &["uabi", "abilList", "UnitAbilities", "abilityList", "", "", "abil", "0", "1", "1", "1"],
        ]),
    );
    dir.write("map/Units/UnitData.slk", &testdir::slk(&[&["unitID", "race", "isbldg"], &["hfoo", "human", "0"], &["ogru", "orc", "0"], &["Hpal", "human", "0"], &["htow", "human", "1"]]));
    dir.write("map/Units/UnitBalance.slk", &testdir::slk(&[&["unitBalanceID", "HP", "spd"], &["hfoo", "420", "270"], &["ogru", "700", "270"]]));
    dir.write("map/Units/HumanUnitStrings.txt", b"[hfoo]\nName=Footman\n");
    dir.write("map/Units/UnitAbilities.slk", &testdir::slk(&[&["unitAbilID", "abilList"], &["hfoo", "AHhb,Adef"]]));
    dir.write("map/Units/HumanAbilityStrings.txt", b"[AHhb]\nName=Holy Light\n");
    dir.write("map/Units/AbilityData.slk", &testdir::slk(&[&["alias", "code"], &["AHhb", "AHhb"]]));
    dir.write("map/UI/UnitEditorData.txt", b"[attackType]\n00=normal,WESTRING_A\n01=pierce,Pierce\nNumValues=2\n\n[targetList]\n00=air,Air\n01_Alt=aliv\n01=alive,Alive\n");
    dir.write("map/UI/WorldEditStrings.txt", b"[WorldEditStrings]\nWESTRING_A=Normal\n");
    let mut s = Session::open(dir.path()).unwrap();
    s.draw();
    let said = |msgs: &[ServerMsg]| match msgs.last() {
        Some(ServerMsg::State(st)) => st.message.clone(),
        m => panic!("{m:?}"),
    };
    let list = |s: &mut Session| match s.object_list(0) {
        ServerMsg::ObjectList(l) => l.objects,
        m => panic!("{m:?}"),
    };
    let fields = |s: &mut Session, id: &str| match s.object_fields(0, id) {
        ServerMsg::ObjectFields(f) => f,
        m => panic!("{m:?}"),
    };
    // The map's assets, as their file is now; a field's by its name.
    let assets = |s: &mut Session, k: u8| match s.object_list(k) {
        ServerMsg::ObjectList(l) => l.objects,
        m => panic!("{m:?}"),
    };
    assert_eq!(assets(&mut s, 100).len(), 0);
    dir.write("map/assets.bni", format!("[model]\nname=Blue\ningame=A.mdx\n[texture]\nname=Icon\nhash={}\n", "a".repeat(64)).as_bytes());
    let (m, t) = (assets(&mut s, 100), assets(&mut s, 101));
    assert!(m.len() == 1 && m[0].1 == "Blue" && m[0].0.starts_with("bundle:") && m[0].0.ends_with(".mdx"), "{m:?}");
    assert!(t.len() == 1 && t[0].0 == t[0].4 && t[0].0.len() == 71, "{t:?}");
    let groups: Vec<(String, String)> = list(&mut s).into_iter().map(|o| (o.0, o.2)).collect();
    assert_eq!(groups, [
        ("htow".to_string(), "Melee · human · Buildings".to_string()),
        ("Hpal".into(), "Melee · human · Heroes".into()),
        ("hfoo".into(), "Melee · human · Units".into()),
        ("ogru".into(), "Melee · orc · Units".into()),
    ]);
    // The field types' values first, their names World Editor's.
    let first = s.object_list_first(0);
    let ServerMsg::ObjectEnums(enums) = &first[0] else { panic!("{first:?}") };
    assert_eq!(enums[0], ("attackType".into(), false, vec![("normal".into(), "Normal".into()), ("pierce".into(), "Pierce".into())]));
    assert_eq!((enums[1].0.as_str(), enums[1].1, enums[1].2.len()), ("targetList", true, 2));
    assert!(matches!(&s.object_list_first(0)[..], [ServerMsg::ObjectList(_)]), "once");
    let f = fields(&mut s, "hfoo");
    let row = |f: &crate::protocol::ObjectFieldsMsg, id: &str| f.fields.iter().find(|r| r.field == id).cloned().unwrap();
    assert_eq!((row(&f, "uabi").value.as_str(), row(&f, "uabi").hint.as_str()), ("AHhb,Adef", "Holy Light, Adef"), "an id list's names");
    let ids = |f: &crate::protocol::ObjectFieldsMsg| f.fields.iter().map(|r| r.field.as_str()).collect::<Vec<_>>().join(" ");
    assert_eq!(ids(&f), "uabi umvs uhpm ubdg unam", "by category: abil, move, stats, text; a unit's");
    assert_eq!(ids(&fields(&mut s, "Hpal")), "uabi umvs uhpm ustr ubdg unam", "a hero's");
    assert_eq!(ids(&fields(&mut s, "htow")), "uabi uhpm ubdg unam", "a building's");
    assert_eq!((row(&f, "uhpm").value.as_str(), row(&f, "uhpm").changed), ("420", false));
    // Set in its limits, an undo each; empty: the game's again.
    // Past World Editor's limits: set, said (the game takes it).
    assert!(said(&s.object_set(0, "hfoo", "uhpm", 0, 0, "0")).contains("past World Editor's 1 to 100000"));
    assert_eq!(said(&s.object_set(0, "hfoo", "uhpm", 0, 0, "500")), "");
    assert_eq!(said(&s.object_set(0, "hfoo", "unam", 0, 0, "Swordsman")), "");
    let f = fields(&mut s, "hfoo");
    assert_eq!((row(&f, "uhpm").value.as_str(), row(&f, "uhpm").default.as_str(), row(&f, "uhpm").changed), ("500", "420", true));
    assert_eq!(s.types.as_ref().unwrap().get(w3abdhqtu_rs::Kind::Unit, "hfoo", "HP"), Some("500"), "the types follow");
    let o = &list(&mut s)[2];
    assert_eq!((o.0.as_str(), o.1.as_str(), o.2.as_str(), o.3, o.5.as_str()), ("hfoo", "Swordsman", "Melee · human · Units", 1, "human"), "its race too (the list's filters)");
    s.object_set(0, "hfoo", "uhpm", 0, 0, "");
    assert!(!row(&fields(&mut s, "hfoo"), "uhpm").changed);
    // A custom one: its id World Editor's, its base's changes copied.
    let made = s.object_new(0, "hfoo");
    assert!(made.iter().any(|m| matches!(m, ServerMsg::ObjectPalette(p) if p.iter().any(|e| e.id == "h000" && e.custom))), "the palette has it");
    assert!(matches!(&made[1], ServerMsg::ObjectFields(f) if f.id == "h000" && f.base == "hfoo"), "{made:?}");
    assert!(said(&s.object_new(0, "zzzz")).contains("isn't an object"));
    s.object_set(0, "h000", "uhpm", 0, 0, "900");
    let o = &list(&mut s)[4];
    assert_eq!((o.0.as_str(), o.1.as_str(), o.2.as_str(), o.3, o.5.as_str()), ("h000", "Swordsman", "Custom · Melee · human · Units", 2, "human"), "its base's name change copied");
    assert_eq!(row(&fields(&mut s, "h000"), "uhpm").value, "900");
    // Copied and pasted: its base, its changes.
    let pasted = s.object_new(0, "h000");
    assert!(matches!(&pasted[1], ServerMsg::ObjectFields(f) if f.id == "h001" && f.base == "hfoo"), "{pasted:?}");
    assert_eq!(row(&fields(&mut s, "h001"), "uhpm").value, "900");
    s.undo(false);
    // Deleted, undone.
    s.object_delete(0, "h000");
    assert_eq!(list(&mut s).len(), 4);
    let undone = s.undo(false);
    assert!(matches!(undone.iter().find(|m| matches!(m, ServerMsg::ObjectList(_))), Some(ServerMsg::ObjectList(l)) if l.objects.len() == 5));
    // Saved into the root.
    assert!(said(&save(&mut s)).contains("war3map.w3u"));
    let back = w3abdhqtu_rs::parse(&std::fs::read(dir.path().join("map/war3map.w3u")).unwrap(), w3abdhqtu_rs::Kind::Unit).unwrap();
    assert_eq!((back.originals.len(), back.customs.len()), (1, 1));
    // Its text form: the editor's change goes to it, typed in it the editor follows.
    let path = dir.path().join("map/war3map.w3u").display().to_string();
    let text = s.piece_text("war3map.w3u", &path).unwrap();
    assert!(text.contains("[h000]") && text.contains("HP=900"), "{text}");
    s.text_changed(&path, &text);
    s.object_set(0, "h000", "uhpm", 0, 0, "950");
    let out = s.sync_docs();
    assert!(matches!(&out[..], [ServerMsg::TextOut { text, .. }] if text.contains("HP=950")), "{out:?}");
    let typed = s.piece_text("war3map.w3u", &path).unwrap().replace("HP=950", "HP=990");
    let msgs = s.text_changed(&path, &typed);
    assert!(matches!(&msgs[0], ServerMsg::ObjectList(_)), "{msgs:?}");
    assert_eq!(row(&fields(&mut s, "h000"), "uhpm").value, "990");
}

#[test]
fn an_objects_string_of_the_map_shown_as_its_text_and_set_in_war3map_wts() {
    let dir = TestDir::new("session-object-strings");
    dir.write("wc3.bni", b"[map]\nroot=map\n");
    dir.write("map/war3map.w3e", &testdir::terrain());
    dir.write("map/Units/UnitMetaData.slk", &testdir::slk(&[&["ID", "field", "slk", "type", "category"], &["unam", "Name", "Profile", "string", "text"]]));
    dir.write("map/Units/UnitData.slk", &testdir::slk(&[&["unitID", "race"], &["hfoo", "human"]]));
    dir.write("map/war3map.wts", "\u{FEFF}STRING 7\n{\nKnight of the Map\n}\n".as_bytes());
    let mut data = w3abdhqtu_rs::ObjectData::new(w3abdhqtu_rs::Kind::Unit);
    data.version = 2;
    crate::objdata::set(&mut data, parser_rs::bin::Rawcode(*b"hfoo"), parser_rs::bin::Rawcode(*b"unam"), 0, 0, Some(w3abdhqtu_rs::Value::Str("TRIGSTR_007".into())));
    dir.write("map/war3map.w3u", &data.to_bytes().unwrap());
    let mut s = Session::open(dir.path()).unwrap();
    s.draw();
    let name = |s: &mut Session| match s.object_fields(0, "hfoo") {
        ServerMsg::ObjectFields(f) => (f.name.clone(), f.fields[0].value.clone()),
        m => panic!("{m:?}"),
    };
    assert_eq!(name(&mut s), ("Knight of the Map".into(), "Knight of the Map".into()));
    // Typed: the string set, the field still naming it.
    let msgs = s.object_set(0, "hfoo", "unam", 0, 0, "Knight Renamed");
    assert!(matches!(msgs.last(), Some(ServerMsg::State(st)) if st.message.is_empty() && st.dirty), "{msgs:?}");
    assert_eq!(name(&mut s), ("Knight Renamed".into(), "Knight Renamed".into()));
    let mods: Vec<_> = s.placed.objects[&w3abdhqtu_rs::Kind::Unit].originals[0].mods().map(|m| m.value.clone()).collect();
    assert_eq!(mods, [w3abdhqtu_rs::Value::Str("TRIGSTR_007".into())]);
    s.undo(false);
    assert_eq!(name(&mut s).0, "Knight of the Map");
    s.undo(true);
    // A copy names a string of its own, the same text; undone as one.
    let copy = s.object_new(0, "hfoo");
    assert!(matches!(&copy[1], ServerMsg::ObjectFields(f) if f.name == "Knight Renamed"), "{copy:?}");
    let mods: Vec<_> = s.placed.objects[&w3abdhqtu_rs::Kind::Unit].customs[0].mods().map(|m| m.value.clone()).collect();
    assert_eq!(mods, [w3abdhqtu_rs::Value::Str("TRIGSTR_008".into())]);
    s.object_set(0, "h000", "unam", 0, 0, "The Copy");
    assert_eq!(name(&mut s).0, "Knight Renamed", "the original's string untouched");
    s.undo(false);
    s.undo(false);
    assert!(s.placed.objects[&w3abdhqtu_rs::Kind::Unit].customs.is_empty() && !s.placed.strings.as_ref().unwrap().0.contains("STRING 8"));
    let saved = save(&mut s);
    assert!(matches!(saved.last(), Some(ServerMsg::State(st)) if st.message.contains("war3map.wts")), "{saved:?}");
    assert_eq!(std::fs::read_to_string(dir.path().join("map/war3map.wts")).unwrap(), "\u{FEFF}STRING 7\n{\nKnight Renamed\n}\n");
}

#[test]
fn the_maps_info_shown_set_its_strings_in_war3map_wts_undone_and_saved() {
    let dir = TestDir::new("session-info");
    dir.write("wc3.bni", b"[map]\nroot=map\n");
    dir.write("map/war3map.w3e", &testdir::terrain());
    let mut info = w3i_rs::parse(&testdir::info()).unwrap();
    info.name = "TRIGSTR_001".into();
    info.players = vec![w3i_rs::Player { number: 0, kind: 1, race: 1, name: "Red".into(), ..Default::default() }];
    info.forces = vec![w3i_rs::Force { flags: 0, players: 1, name: "Force 1".into() }];
    dir.write("map/war3map.w3i", &info.to_bytes().unwrap());
    dir.write("map/war3map.wts", b"STRING 1\n{\nThe Map\n}\n");
    let mut s = Session::open(dir.path()).unwrap();
    s.draw();
    let get = |s: &Session, k: &str| s.info_fields().into_iter().find(|(f, _)| f == k).map(|(_, v)| v);
    let said = |msgs: &[ServerMsg]| match msgs.last() {
        Some(ServerMsg::State(st)) => st.message.clone(),
        m => panic!("{m:?}"),
    };
    assert_eq!(get(&s, "name").as_deref(), Some("The Map"), "a string of the map's as its text");
    assert_eq!(get(&s, "tft").as_deref(), Some("1"));
    assert_eq!(get(&s, "player.0.name").as_deref(), Some("Red"));
    assert_eq!(get(&s, "force.0.players").as_deref(), Some("1"));
    // Its name a string: the string set; the author a text: set.
    let msgs = s.info_set("name", "The Renamed Map");
    assert!(matches!(&msgs[1], ServerMsg::Map(m) if m.name == "The Renamed Map"), "{msgs:?}");
    assert_eq!(s.info.as_ref().unwrap().name, "TRIGSTR_001");
    assert_eq!(said(&s.info_set("author", "Someone")), "");
    assert_eq!(said(&s.info_set("fog_style", "2")), "");
    assert_eq!(said(&s.info_set("fog_color", "255,0,0,255")), "");
    assert_eq!(said(&s.info_set("player.0.race", "2")), "");
    assert_eq!(said(&s.info_set("force.0.flags", "3")), "");
    assert_eq!(said(&s.info_set("weather", "RAhr")), "");
    assert!(said(&s.info_set("fog_style", "7")).contains("0 to 2"));
    assert!(said(&s.info_set("fog_color", "300,0,0,0")).contains("r,g,b,a"));
    assert!(said(&s.info_set("player.3.name", "X")).contains("no player 3"));
    assert!(said(&s.info_set("nothing", "X")).contains("no field nothing"));
    let i = s.info.as_ref().unwrap();
    assert_eq!((i.author.as_str(), i.fog.style, i.fog.color, i.players[0].race, i.forces[0].flags, i.weather.to_string().as_str()), ("Someone", 2, [0, 0, 255, 255], 2, 3, "RAhr"));
    assert_eq!(get(&s, "fog_color").as_deref(), Some("255,0,0,255"));
    s.undo(false);
    assert_eq!(get(&s, "weather").as_deref(), Some(""));
    s.undo(true);
    let saved = save(&mut s);
    assert!(said(&saved).contains("war3map.w3i") && said(&saved).contains("war3map.wts"), "{saved:?}");
    let back = w3i_rs::parse(&std::fs::read(dir.path().join("map/war3map.w3i")).unwrap()).unwrap();
    assert_eq!((back.author.as_str(), back.players[0].race), ("Someone", 2));
    // Players and forces added and taken out (a player out of its forces too).
    assert_eq!(said(&s.info_set("player.add", "3")), "");
    assert!(said(&s.info_set("player.add", "3")).contains("there already"));
    assert!(said(&s.info_set("player.add", "30")).contains("1 to 12"));
    assert_eq!(get(&s, "player.1.name").as_deref(), Some("Player 4"));
    assert_eq!(said(&s.info_set("force.add", "")), "");
    assert_eq!(said(&s.info_set("force.1.players", "9")), "");
    assert_eq!(said(&s.info_set("player.1.remove", "")), "");
    assert_eq!((get(&s, "player.1.name"), get(&s, "force.1.players").as_deref()), (None, Some("1")));
    assert_eq!(said(&s.info_set("force.0.remove", "")), "");
    assert_eq!(get(&s, "force.0.name").as_deref(), Some("Force 2"));
    // The tech tree and the upgrades.
    assert_eq!(said(&s.info_set("techs", "AHbz:3;hfoo:1")), "");
    assert_eq!(said(&s.info_set("upgrades", "Rhme:0:2:1;Rhar:1:0:3")), "");
    assert!(said(&s.info_set("upgrades", "Rhme:0:5:1")).contains("availability 0 to 2"));
    assert!(said(&s.info_set("techs", "toolong:1")).contains("four characters"));
    assert_eq!((get(&s, "techs").as_deref(), get(&s, "upgrades").as_deref()), (Some("AHbz:3;hfoo:1"), Some("Rhme:0:2:1;Rhar:1:0:3")));
    assert_eq!(s.info.as_ref().unwrap().upgrades[1], w3i_rs::Upgrade { players: 3, id: parser_rs::bin::Rawcode(*b"Rhar"), level: 1, availability: 0 });
    // Random groups and item tables.
    assert_eq!(said(&s.info_set("unit_table.add", "")), "");
    assert_eq!(said(&s.info_set("unit_table.0.columns", "0,2")), "");
    assert_eq!(said(&s.info_set("unit_table.0.rows", "60:hfoo,ratc;40:hkni,")), "");
    assert!(said(&s.info_set("unit_table.0.rows", "60:hfoo")).contains("1 ids for 2 columns"));
    assert!(said(&s.info_set("unit_table.0.rows", "60:hfoo,ratc;50:hkni,ratc")).contains("110%"));
    assert!(said(&s.info_set("unit_table.0.columns", "0,5")).contains("a column is"));
    assert_eq!(get(&s, "unit_table.0.name").as_deref(), Some("Random Group 1"));
    assert_eq!(get(&s, "unit_table.0.rows").as_deref(), Some("60:hfoo,ratc;40:hkni,"));
    assert_eq!(said(&s.info_set("unit_table.0.columns", "0")), "");
    assert_eq!(get(&s, "unit_table.0.rows").as_deref(), Some("60:hfoo;40:hkni"), "its rows cut to its columns");
    assert_eq!(said(&s.info_set("item_table.add", "Loot")), "");
    assert_eq!(said(&s.info_set("item_table.0.sets", "ratc:50,ckng:50;sreg:100")), "");
    assert_eq!(get(&s, "item_table.0.sets").as_deref(), Some("ratc:50,ckng:50;sreg:100"));
    assert_eq!(s.info.as_ref().unwrap().item_tables[0].sets[0][0], (50, parser_rs::bin::Rawcode(*b"ratc")));
    assert_eq!(said(&s.info_set("item_table.0.remove", "")), "");
    assert_eq!(get(&s, "item_table.0.name"), None);
    // Its text form: the editor's change goes to it, typed in it the editor follows.
    let path = dir.path().join("map/war3map.w3i").display().to_string();
    let text = s.piece_text("war3map.w3i", &path).unwrap();
    s.text_changed(&path, &text);
    s.info_set("author", "Another");
    let out = s.sync_docs();
    assert!(matches!(&out[..], [ServerMsg::TextOut { text, .. }] if text.contains("Another")), "{out:?}");
    let typed = s.piece_text("war3map.w3i", &path).unwrap().replace("Another", "Typed In Text");
    let msgs = s.text_changed(&path, &typed);
    assert!(matches!(&msgs[1], ServerMsg::Map(m) if m.author == "Typed In Text"), "{msgs:?}");
}

#[test]
fn the_scripts_names_of_what_a_click_on_the_map_picks_for_a_triggers_parameter() {
    let dir = TestDir::new("session-map-names");
    dir.write("wc3.bni", b"[map]\nroot=map\n");
    dir.write("map/war3map.w3e", &testdir::terrain());
    let mut regions = w3r_rs::Regions::new();
    regions.regions.push(w3r_rs::Region::new("My Spawn 1", -64.0, -64.0, 64.0, 64.0, 0));
    dir.write("map/war3map.w3r", &regions.to_bytes().unwrap());
    let mut s = Session::open(dir.path()).unwrap();
    s.draw();
    s.camera_view(-1, [1.0, 0.5, 0.0, 10.0, 0.0, -1.0, 70.0, 0.0]);
    s.camera_rename(0, "Intro Cam!");
    let down = [0.0, 0.0, -1.0];
    let name = |m: ServerMsg| match m {
        ServerMsg::MapName { name, said, .. } => (name, said),
        m => panic!("{m:?}"),
    };
    // (1, 0.5) cells: (0, 0), inside the region.
    assert_eq!(name(s.map_name("rect", -1, [1.0, 0.5, 10.0], down, &Default::default())), ("gg_rct_My_Spawn_1".into(), "My Spawn 1".into()));
    assert!(name(s.map_name("rect", -1, [2.0, 0.5, 10.0], down, &Default::default())).1.contains("No region there"));
    assert_eq!(name(s.map_name("camerasetup", 0, [0.0; 3], down, &Default::default())).0, "gg_cam_Intro_Cam_u", "World Editor's: a name ending in _ gets a u");
    assert!(name(s.map_name("camerasetup", 3, [0.0; 3], down, &Default::default())).1.contains("No camera"));
    assert!(name(s.map_name("unit", -1, [1.0, 0.5, 10.0], down, &Default::default())).1.contains("No unit there"));
    assert!(name(s.map_name("integer", -1, [1.0, 0.5, 10.0], down, &Default::default())).1.contains("Nothing of type integer"));
    // And back: what a name is, and where.
    let find = |s: &Session, n: &str| match s.map_find(n) {
        ServerMsg::MapFound { what, index, at, said, .. } => (what, index, at, said),
        m => panic!("{m:?}"),
    };
    assert_eq!(find(&s, "gg_rct_My_Spawn_1"), (2, 0, [0.0, 0.0, 0.0], "My Spawn 1".to_string()));
    assert_eq!(find(&s, "gg_cam_Intro_Cam_u").0, 3);
    s.place_step(true, Meet::Blocked, 2, "hfoo", 0, Default::default(), &Default::default(), [1.0, 0.5, 10.0], down);
    let n = s.placed.units.as_ref().unwrap().units[0].number;
    assert_eq!(find(&s, &format!("gg_unit_hfoo_{n:04}")).0, 1);
    assert!(find(&s, "gg_unit_hfoo_0999").3.contains("no gg_unit_hfoo_0999"));
    assert!(find(&s, "udg_Hero").3.contains("no name of what's on the map"));
}

#[test]
fn the_camera_bounds_set_by_their_sides_within_the_map_and_from_the_playable_area() {
    let dir = TestDir::new("session-camera-bounds");
    dir.write("wc3.bni", b"[map]\nroot=map\n");
    dir.write("map/war3map.w3e", &terrain_32());
    let mut info = w3i_rs::parse(&testdir::info()).unwrap();
    info.camera_complements = [2, 2, 2, 2];
    dir.write("map/war3map.w3i", &info.to_bytes().unwrap());
    let mut s = Session::open(dir.path()).unwrap();
    s.draw();
    let get = |s: &Session, k: &str| s.info_fields().into_iter().find(|(f, _)| f == k).map(|(_, v)| v).unwrap();
    let said = |msgs: &[ServerMsg]| match msgs.last() {
        Some(ServerMsg::State(st)) => st.message.clone(),
        m => panic!("{m:?}"),
    };
    let (x0, y0) = (s.terrain.offset_x, s.terrain.offset_y);
    assert_eq!(get(&s, "camera.extent"), format!("{},{},{},{}", x0, y0, x0 + 32.0 * 128.0, y0 + 32.0 * 128.0));
    // From the playable area: four cells in on the sides, two at the bottom and top.
    let msgs = s.info_set("camera.reset", "");
    assert!(msgs.iter().any(|m| matches!(m, ServerMsg::Overlays(_))), "the bounds' lines again");
    assert_eq!(get(&s, "camera.left"), format!("{}", x0 + 6.0 * 128.0));
    assert_eq!(get(&s, "camera.top"), format!("{}", y0 + 28.0 * 128.0));
    // A side: the corners a rectangle still.
    assert_eq!(said(&s.info_set("camera.left", &format!("{}", x0 + 512.0))), "");
    let b = s.info.as_ref().unwrap().camera_bounds;
    assert_eq!((b[0], b[4]), (x0 + 512.0, x0 + 512.0));
    // Past the map, or past the other side: said, kept.
    assert!(said(&s.info_set("camera.right", &format!("{}", x0 + 40.0 * 128.0))).contains("within the map"));
    assert!(said(&s.info_set("camera.left", &format!("{}", x0 + 30.0 * 128.0))).contains("within the map"));
    assert_eq!(s.info.as_ref().unwrap().camera_bounds[0], x0 + 512.0);
    s.undo(false);
    assert_eq!(get(&s, "camera.left"), format!("{}", x0 + 6.0 * 128.0));
}

#[test]
fn a_doodad_raised_stays_as_far_over_the_ground_moved_and_pasted() {
    let dir = TestDir::new("session-raised");
    dir.write("wc3.bni", b"[map]\nroot=map\n");
    dir.write("map/war3map.w3e", &testdir::terrain());
    dir.write("map/Doodads/Doodads.slk", &testdir::slk(&[&["doodID", "file", "numVar"], &["LTrc", "Doodads\\Rock", "1"]]));
    let mut s = Session::open(dir.path()).unwrap();
    s.draw();
    let down = [0.0, 0.0, -1.0];
    s.place_step(true, Meet::Blocked, 0, "LTrc", 0, Default::default(), &Default::default(), [1.0, 0.5, 10.0], down);
    let over = |s: &Session, i: usize| {
        let p = s.placed.doodads.as_ref().unwrap().doodads[i].placement.clone();
        (p.x, (p.z - s.ground_z(p.x, p.y).unwrap()).round())
    };
    let z = s.placed.doodads.as_ref().unwrap().doodads[0].placement.z;
    s.thing_set(&[(0, 0)], "z", z + 64.0);
    s.move_thing(0, 0, [1.5, 0.5, 10.0], down, true);
    s.move_thing(0, 0, [2.0, 0.5, 10.0], down, false);
    s.stroke_end();
    assert_eq!(over(&s, 0), (128.0, 64.0));
    // Under the mouse at its height: a slanting ray meets it half a cell
    // before the ground it's over.
    let g = s.ground_z(64.0, 0.0).unwrap() / 128.0;
    let slant = [std::f32::consts::FRAC_1_SQRT_2, 0.0, -std::f32::consts::FRAC_1_SQRT_2];
    s.move_thing(0, 0, [0.5, 0.5, g + 1.5], slant, true);
    s.stroke_end();
    assert_eq!((over(&s, 0).0.round(), over(&s, 0).1), (64.0, 64.0));
    s.group_move(true, &[(0, 0)], [1.0, 0.5, 10.0], down, Meet::Blocked, false);
    s.group_move(false, &[(0, 0)], [1.25, 0.5, 10.0], down, Meet::Blocked, false);
    s.stroke_end();
    assert_eq!((over(&s, 0).0.round(), over(&s, 0).1), (96.0, 64.0));
    // By the grid: from 96 by -0.4 of a tile, 45, to 64; by -0.8, -6, to 0.
    for (x, to) in [(0.6, 64.0), (0.2, 0.0)] {
        s.group_move(true, &[(0, 0)], [1.0, 0.5, 10.0], down, Meet::Close, true);
        s.group_move(false, &[(0, 0)], [x, 0.5, 10.0], down, Meet::Close, true);
        s.stroke_end();
        assert_eq!(over(&s, 0), (to, 64.0));
        s.undo(false);
    }
    s.copy(&[(0, 0)], None);
    s.paste([1.0, 0.5, 10.0], down, Meet::Blocked, 0.0);
    assert_eq!((over(&s, 1).0.round(), over(&s, 1).1), (0.0, 64.0));
}

/// A house of doodads with heights given (a wall, a roof over it), copied
/// to uneven ground: the roof as far over the wall as it was, both fixed;
/// one on the ground stays the ground's; the heights reset, on the ground
/// all and up with it again.
#[test]
fn doodads_with_heights_go_together_and_are_put_on_the_ground_again() {
    let dir = TestDir::new("session-heights");
    dir.write("wc3.bni", b"[map]\nroot=map\n");
    dir.write("map/war3map.w3e", &terrain_32());
    dir.write("map/Doodads/Doodads.slk", &testdir::slk(&[&["doodID", "file", "numVar"], &["LTrc", "Doodads\\Rock", "1"]]));
    let mut s = Session::open(dir.path()).unwrap();
    s.draw();
    let down = [0.0, 0.0, -1.0];
    for (first, x) in [(true, 4.0), (true, 6.0), (true, 5.0)] {
        s.place_step(first, Meet::Blocked, 0, "LTrc", 0, Default::default(), &Default::default(), [x, 4.0, 10.0], down);
        s.stroke_end();
    }
    let at = |s: &Session, i: usize| {
        let d = &s.placed.doodads.as_ref().unwrap().doodads[i];
        (d.placement.clone(), d.flags)
    };
    let ground = |s: &Session, i: usize| { let p = at(s, i).0; s.ground_z(p.x, p.y).unwrap() };
    let g = ground(&s, 0);
    s.thing_set(&[(0, 0)], "z", g + 32.0);
    s.thing_set(&[(0, 1)], "z", g + 128.0);
    // A hill under where the second goes.
    let hill = crate::edit::Brush { tool: crate::edit::Tool::Raise, size: 2.0, strength: 1.0, texture: None, cliff: -1, flags: 0, variation: -1, pull: true, again: false, shape: crate::edit::Shape::Circle, mask: Vec::new() };
    s.brush([21.0, 20.0, 10.0], down, &hill, true);
    s.stroke_end();
    s.copy(&[(0, 0), (0, 1), (0, 2)], None);
    s.paste([20.0, 20.0, 10.0], down, Meet::Blocked, 0.0);
    assert!((ground(&s, 4) - ground(&s, 3)).abs() > 16.0, "uneven ground");
    let (wall, roof, stone) = (at(&s, 3), at(&s, 4), at(&s, 5));
    assert_eq!((roof.0.z - wall.0.z).round(), 96.0);
    assert_eq!((wall.0.z - ground(&s, 3)).round(), 32.0);
    assert_eq!((wall.1, roof.1, stone.1), (6, 6, 2));
    assert!((stone.0.z - ground(&s, 5)).abs() < 0.5);
    // Moved together: the same.
    let house = [(0, 3), (0, 4)];
    s.group_move(true, &house, [20.0, 20.0, 10.0], down, Meet::Blocked, false);
    s.group_move(false, &house, [21.0, 20.0, 10.0], down, Meet::Blocked, false);
    s.stroke_end();
    assert_eq!((at(&s, 4).0.z - at(&s, 3).0.z).round(), 96.0);
    // Raised by a number: from where it stands, fixed.
    s.group_shift(true, &[(0, 5)], [0.0, 0.0, 40.0], 0.0, false, [1.0; 3], 1.0);
    s.stroke_end();
    assert_eq!(((at(&s, 5).0.z - ground(&s, 5)).round(), at(&s, 5).1), (40.0, 6));
    // Reset: on the ground, up with it again; one undo.
    let field = |s: &Session, i: u32| s.thing(0, i).fields.into_iter().find(|(n, _)| n == "fixed_z").unwrap().1;
    assert_eq!(field(&s, 4), 1.0);
    s.thing_set(&[(0, 3), (0, 4), (0, 5)], "fixed_z", 0.0);
    for i in 3..6 {
        assert!((at(&s, i).0.z - ground(&s, i)).abs() < 0.5);
        assert_eq!((at(&s, i).1, field(&s, i as u32)), (2, 0.0));
    }
    s.undo(false);
    assert_eq!((at(&s, 4).1, (at(&s, 4).0.z - at(&s, 3).0.z).round()), (6, 96.0));
}

/// A doodad drawn as big as the game draws it: each way within its type's
/// limits, times its `defScale`; a scale past them kept in the file, said.
#[test]
fn a_doodads_scale_drawn_within_its_types_limits() {
    let dir = TestDir::new("session-scale-limits");
    dir.write("wc3.bni", b"[map]\nroot=map\n");
    dir.write("map/war3map.w3e", &testdir::terrain());
    dir.write("map/Doodads/Doodads.slk", &testdir::slk(&[&["doodID", "file", "numVar", "minScale", "maxScale", "defScale"], &["LTrc", "Doodads\\Rock", "1", "0.8", "1.2", "1.5"]]));
    let mut s = Session::open(dir.path()).unwrap();
    s.draw();
    s.place_step(true, Meet::Blocked, 0, "LTrc", 0, Default::default(), &Default::default(), [1.0, 0.5, 10.0], [0.0, 0.0, -1.0]);
    let drawn = |s: &Session| {
        let o = s.objects.as_ref().unwrap();
        let i = o.models.iter().find(|m| !m.instances.is_empty()).unwrap().instances.clone();
        [4, 5, 6].map(|k| (i[k] * 128.0 * 100.0).round() / 100.0)
    };
    let said = |msgs: &[ServerMsg]| if let Some(ServerMsg::State(st)) = msgs.last() { st.message.clone() } else { panic!() };
    assert_eq!(s.placed.doodads.as_ref().unwrap().doodads[0].placement.scale, [1.0; 3]);
    assert_eq!(drawn(&s), [1.5; 3]);
    assert_eq!(said(&s.thing_set(&[(0, 0)], "scale_x", 1.1)), "");
    assert!(said(&s.thing_set(&[(0, 0)], "scale_z", 3.0)).contains("no bigger than 1.2"));
    s.thing_set(&[(0, 0)], "scale_y", 0.5);
    assert_eq!(drawn(&s), [1.65, 1.2, 1.8]);
    assert_eq!(s.placed.doodads.as_ref().unwrap().doodads[0].placement.scale, [1.1, 0.5, 3.0]);
    assert!(said(&s.group_shift(true, &[(0, 0)], [0.0; 3], 0.0, false, [2.0; 3], 1.0)).contains("no bigger than 1.2"));
}

/// The frame of several things: scaled as many times as every one's type
/// lets it, one past its own already not holding the rest; stretched, they
/// go apart, a side of them all where it was.
#[test]
fn several_things_scaled_as_one_by_their_frame() {
    let dir = TestDir::new("session-frame-several");
    dir.write("wc3.bni", b"[map]\nroot=map\n");
    dir.write("map/war3map.w3e", &testdir::terrain());
    dir.write("map/Doodads/Doodads.slk", &testdir::slk(&[&["doodID", "file", "numVar", "minScale", "maxScale", "fixedRot"], &["LTrc", "Doodads\\Rock", "1", "0.5", "4", "-1"], &["LTrd", "Doodads\\Rock", "1", "0.8", "2", "270"]]));
    let mut s = Session::open(dir.path()).unwrap();
    s.draw();
    for (id, x) in [("LTrc", 0.5), ("LTrd", 1.5)] {
        s.place_step(true, Meet::Ignored, 0, id, 0, Default::default(), &Default::default(), [x, 0.5, 10.0], [0.0, 0.0, -1.0]);
    }
    let both = [(0, 0), (0, 1)];
    let frame = |s: &Session, t: &[(u8, u32)]| s.things_asked(t).unwrap().frame.unwrap();
    let f = frame(&s, &both);
    assert_eq!((f.count, f.low, f.high, f.turns), (2, [0.8; 3], [2.0; 3], true));
    let f = frame(&s, &[(0, 1)]);
    assert_eq!((f.count, f.low, f.high, f.turns), (1, [0.8; 3], [2.0; 3], false));
    let at = |s: &Session| s.placed.doodads.as_ref().unwrap().doodads.iter().map(|d| (d.placement.x, d.placement.scale)).collect::<Vec<_>>();
    let was = at(&s);
    // Twice as long, the first one's place kept: half their distance on.
    let half = (was[1].0 - was[0].0) / 2.0;
    s.group_shift(true, &both, [half, 0.0, 0.0], 0.0, true, [2.0, 1.0, 1.0], 1.0);
    s.stroke_end();
    let now = at(&s);
    assert_eq!((now[0].0, now[1].0 - now[0].0, now[0].1, now[1].1), (was[0].0, half * 4.0, [2.0, 1.0, 1.0], [2.0, 1.0, 1.0]));
    // Its x at its most, the others' ways still free; past it, not smaller by force.
    assert_eq!(frame(&s, &both).high, [1.0, 2.0, 2.0]);
    s.thing_set(&[(0, 1)], "scale_x", 3.0);
    let f = frame(&s, &both);
    assert_eq!((f.high, f.low[0]), ([1.0, 2.0, 2.0], 0.8f32 / 3.0));
}

/// Dragged onto a step a carpet lies on it, and back on the ground beside
/// it; stairs themselves go along the ground; what's moved with its step
/// goes with it.
#[test]
fn a_doodad_lies_on_the_steps_its_dragged_to() {
    let dir = TestDir::new("session-steps");
    dir.write("wc3.bni", b"[map]\nroot=map\n");
    dir.write("map/war3map.w3e", &testdir::terrain());
    dir.write("map/Doodads/Doodads.slk", &testdir::slk(&[&["doodID", "file", "numVar", "walkable"], &["LTrc", "Doodads\\Carpet", "1", "0"], &["LTst", "Doodads\\Step", "1", "1"]]));
    // A tread 64 up, 64 wide (across its y: things are placed turned by 270°).
    let g = mdx_rs::Geoset {
        vertices: vec![[-64.0, -32.0, 64.0], [64.0, -32.0, 64.0], [64.0, 32.0, 64.0], [-64.0, 32.0, 64.0]],
        normals: vec![[0.0, 0.0, 1.0]; 4],
        face_types: vec![4],
        face_groups: vec![6],
        faces: vec![0, 1, 2, 0, 2, 3],
        vertex_groups: vec![0; 4],
        matrix_groups: vec![1],
        matrix_indices: vec![0],
        uv_sets: vec![vec![[0.0; 2]; 4]],
        ..Default::default()
    };
    let layer = mdx_rs::Layer { filter_mode: 0, shading: 0, texture_id: 0, texture_animation_id: u32::MAX, coord_id: 0, alpha: 1.0, rest: vec![] };
    let step = mdx_rs::Model {
        chunks: vec![
            mdx_rs::Chunk::Version(800),
            mdx_rs::Chunk::Textures(vec![mdx_rs::Texture { replaceable_id: 1, path: mdx_rs::Fixed::new("", 260), flags: 0 }]),
            mdx_rs::Chunk::Materials(vec![mdx_rs::Material { priority_plane: 0, flags: 0, shader: None, layers: vec![layer] }]),
            mdx_rs::Chunk::Geosets(vec![g]),
        ],
    };
    dir.write("map/Doodads/Step.mdx", &step.to_bytes().unwrap());
    let mut s = Session::open(dir.path()).unwrap();
    s.draw();
    let down = [0.0, 0.0, -1.0];
    let over = |s: &Session, i: usize| {
        let p = s.placed.doodads.as_ref().unwrap().doodads[i].placement.clone();
        (p.x.round(), (p.z - s.ground_z(p.x, p.y).unwrap()).round())
    };
    s.place_step(true, Meet::Blocked, 0, "LTst", 0, Default::default(), &Default::default(), [1.0, 0.5, 10.0], down);
    s.place_step(true, Meet::Blocked, 0, "LTrc", 0, Default::default(), &Default::default(), [1.75, 0.5, 10.0], down);
    assert_eq!((over(&s, 0), over(&s, 1)), ((0.0, 0.0), (96.0, 0.0)));
    // Along the ground, onto the step, off it: one drag.
    s.move_thing(0, 1, [1.5, 0.5, 10.0], down, true);
    assert_eq!(over(&s, 1), (64.0, 0.0));
    s.move_thing(0, 1, [1.1, 0.5, 10.0], down, false);
    assert_eq!(over(&s, 1), (13.0, 64.0));
    s.move_thing(0, 1, [0.5, 0.5, 10.0], down, false);
    assert_eq!(over(&s, 1), (-64.0, 0.0));
    s.move_thing(0, 1, [1.0, 0.5, 10.0], down, false);
    s.stroke_end();
    assert_eq!(over(&s, 1), (0.0, 64.0));
    // Another placed, and one pasted, there: on it too.
    s.place_step(true, Meet::Blocked, 0, "LTrc", 0, Default::default(), &Default::default(), [1.0, 0.5, 10.0], down);
    s.copy(&[(0, 1)], None);
    s.paste([1.1, 0.5, 10.0], down, Meet::Blocked, 0.0);
    assert_eq!((over(&s, 2), over(&s, 3)), ((0.0, 64.0), (13.0, 64.0)));
    s.copy(&[(0, 1)], None);
    s.paste([1.75, 0.5, 10.0], down, Meet::Blocked, 0.0);
    assert_eq!(over(&s, 4), (96.0, 0.0));
    // The step and the carpet on it, together: as they were.
    s.group_move(true, &[(0, 0), (0, 1)], [1.0, 0.5, 10.0], down, Meet::Blocked, false);
    s.group_move(false, &[(0, 0), (0, 1)], [1.5, 0.5, 10.0], down, Meet::Blocked, false);
    s.stroke_end();
    assert_eq!((over(&s, 0), over(&s, 1)), ((64.0, 0.0), (64.0, 64.0)));
    // A step onto a step: along the ground.
    s.place_step(true, Meet::Blocked, 0, "LTst", 0, Default::default(), &Default::default(), [0.5, 0.5, 10.0], down);
    s.move_thing(0, 5, [1.5, 0.5, 10.0], down, true);
    assert_eq!(over(&s, 5), (64.0, 0.0));
    s.thing_set(&[(0, 0)], "x", 0.0);
    s.thing_set(&[(0, 5)], "x", 0.0);
    // Two carpets scaled around their centre (-20), one 10 over the step, the other on the ground: each over the floor it comes to.
    let n = s.placed.doodads.as_ref().unwrap().doodads.len() as u32;
    s.place_step(true, Meet::Blocked, 0, "LTrc", 0, Default::default(), &Default::default(), [1.15625, 0.5, 10.0], down);
    s.place_step(true, Meet::Blocked, 0, "LTrc", 0, Default::default(), &Default::default(), [0.25, 0.5, 10.0], down);
    s.thing_set(&[(0, n + 1)], "x", -60.0);
    let z = s.placed.doodads.as_ref().unwrap().doodads[n as usize].placement.z;
    s.thing_set(&[(0, n)], "z", z + 10.0);
    assert_eq!((over(&s, n as usize), over(&s, n as usize + 1)), ((20.0, 74.0), (-60.0, 0.0)));
    let two = [(0, n), (0, n + 1)];
    s.group_shift(true, &two, [0.0; 3], 0.0, true, [0.9; 3], 1.0);
    assert_eq!((over(&s, n as usize), over(&s, n as usize + 1)), ((16.0, 73.0), (-56.0, 0.0)));
    s.group_shift(false, &two, [0.0; 3], 0.0, true, [1.4; 3], 1.0);
    assert_eq!((over(&s, n as usize), over(&s, n as usize + 1)), ((36.0, 14.0), (-76.0, 0.0)), "off the step, onto the ground");
    // Half a turn: they change places, each on the floor there.
    s.group_shift(false, &two, [0.0; 3], std::f32::consts::PI, true, [1.0; 3], 1.0);
    assert_eq!((over(&s, n as usize), over(&s, n as usize + 1)), ((-60.0, 10.0), (20.0, 64.0)));
    s.group_shift(false, &two, [0.0; 3], 0.0, true, [1.0; 3], 1.0);
    assert_eq!((over(&s, n as usize), over(&s, n as usize + 1)), ((20.0, 74.0), (-60.0, 0.0)));
}

#[test]
fn a_thing_copied_pasted_anew_where_the_ray_meets_the_ground_and_cut() {
    let dir = TestDir::new("session-paste");
    dir.write("wc3.bni", b"[map]\nroot=map\n");
    dir.write("map/war3map.w3e", &testdir::terrain());
    dir.write("map/Doodads/Doodads.slk", &testdir::slk(&[&["doodID", "file", "numVar"], &["LTrc", "Doodads\\Rock", "3"]]));
    let mut s = Session::open(dir.path()).unwrap();
    s.draw();
    let down = [0.0, 0.0, -1.0];
    let said = |msgs: &[ServerMsg]| msgs.iter().rev().find_map(|m| if let ServerMsg::State(st) = m { Some(st.message.clone()) } else { None }).unwrap();
    assert_eq!(said(&s.paste([1.0, 0.5, 10.0], down, Meet::Blocked, 0.0)), "Nothing copied to paste.");
    s.place_step(true, Meet::Blocked, 0, "LTrc", 0, Default::default(), &Default::default(), [1.0, 0.5, 10.0], down);
    s.thing_set(&[(0, 0)], "variation", 2.0);
    s.thing_set(&[(0, 0)], "scale_z", 2.5);
    s.place_step(true, Meet::Blocked, 2, "hfoo", 3, Default::default(), &Default::default(), [1.0, 0.5, 10.0], down);
    s.thing_set_text(&[(1, 0)], "abilities", "AHhb:2:0");
    // A doodad: its variation, scale kept; where the ray meets, a number of its own.
    assert_eq!(said(&s.copy(&[(0, 0)], None)), "");
    let msgs = s.paste([2.0, 0.5, 10.0], down, Meet::Blocked, 0.0);
    assert!(matches!(msgs.last(), Some(ServerMsg::Pasted(t)) if t == &[(0, 1)]), "{msgs:?}");
    let d = &s.placed.doodads.as_ref().unwrap().doodads;
    assert_eq!((d.len(), d[1].placement.x, d[1].placement.variation, d[1].placement.scale[2], d[1].number), (2, 128.0, 2, 2.5, 1));
    // A unit cut (copied, deleted): pasted after, its owner and abilities kept.
    s.copy(&[(1, 0)], None);
    s.delete(1, 0);
    assert!(s.placed.units.as_ref().unwrap().units.is_empty());
    s.paste([2.0, 0.5, 10.0], down, Meet::Blocked, 0.0);
    let u = &s.placed.units.as_ref().unwrap().units;
    assert_eq!((u.len(), u[0].player, u[0].placement.x, u[0].abilities.len()), (1, 3, 128.0, 1));
    // An undo each; a start location not copied.
    s.undo(false);
    assert!(s.placed.units.as_ref().unwrap().units.is_empty());
    s.place_step(true, Meet::Blocked, 2, "sloc", 0, Default::default(), &Default::default(), [1.0, 0.5, 10.0], down);
    assert!(said(&s.copy(&[(1, 0)], None)).contains("start location"));
    assert!(said(&s.copy(&[(0, 9)], None)).contains("no thing 9"));
}

#[test]
fn things_together_moved_turned_copied_pasted_around_the_mouse_and_deleted_one_undo_each() {
    let dir = TestDir::new("session-group");
    dir.write("wc3.bni", b"[map]\nroot=map\n");
    dir.write("map/war3map.w3e", &testdir::terrain());
    dir.write("map/Doodads/Doodads.slk", &testdir::slk(&[&["doodID", "file", "numVar"], &["LTrc", "Doodads\\Rock", "1"]]));
    let mut s = Session::open(dir.path()).unwrap();
    s.draw();
    let down = [0.0, 0.0, -1.0];
    // A doodad at (0, 0), a footman at (128, 0): the game's units.
    s.place_step(true, Meet::Blocked, 0, "LTrc", 0, Default::default(), &Default::default(), [1.0, 0.5, 10.0], down);
    s.place_step(true, Meet::Blocked, 2, "hfoo", 0, Default::default(), &Default::default(), [2.0, 0.5, 10.0], down);
    let both = [(0, 0), (1, 0)];
    let at = |s: &Session| {
        let d = &s.placed.doodads.as_ref().unwrap().doodads;
        let u = &s.placed.units.as_ref().unwrap().units;
        (d.iter().map(|d| (d.placement.x, d.placement.angle)).collect::<Vec<_>>(), u.iter().map(|u| (u.placement.x, u.placement.angle)).collect::<Vec<_>>())
    };
    // Dragged half a cell, then a cell: both a cell right; one undo.
    s.group_move(true, &both, [1.0, 0.5, 10.0], down, Meet::Blocked, false);
    s.group_move(false, &both, [1.5, 0.5, 10.0], down, Meet::Blocked, false);
    s.group_move(false, &both, [2.0, 0.5, 10.0], down, Meet::Blocked, false);
    s.stroke_end();
    assert_eq!(at(&s), (vec![(128.0, 270f32.to_radians())], vec![(256.0, 270f32.to_radians())]));
    s.undo(false);
    assert_eq!((at(&s).0[0].0, at(&s).1[0].0), (0.0, 128.0));
    s.undo(true);
    // Shifted by numbers, typed in three steps: from where they were, one undo; the z and the scale a doodad's.
    let was = at(&s);
    let full = |s: &Session| (s.placed.doodads.as_ref().unwrap().doodads[0].placement.clone(), s.placed.units.as_ref().unwrap().units[0].placement.clone());
    let (d0, u0) = full(&s);
    s.group_shift(true, &both, [1.0, 0.0, 0.0], 0.0, false, [1.0; 3], 1.0);
    s.group_shift(false, &both, [12.0, 0.0, 0.0], 0.0, false, [1.0; 3], 1.0);
    s.group_shift(false, &both, [128.0, -64.0, 32.0], 1.0, false, [2.0, 2.0, 0.5], 1.0);
    s.stroke_end();
    let (d1, u1) = full(&s);
    assert_eq!((d1.x - d0.x, d1.y - d0.y, d1.z - d0.z), (128.0, -64.0, 32.0));
    assert_eq!((u1.x - u0.x, u1.y - u0.y, u1.z - u0.z), (128.0, -64.0, 0.0));
    assert_eq!((d1.scale, u1.scale), ([2.0, 2.0, 0.5], u0.scale));
    assert!((d1.angle - (d0.angle + 1.0)).abs() < 1e-5);
    s.group_shift(true, &both, [0.0; 3], 0.0, false, [0.0; 3], 1.0);
    assert_eq!(full(&s).0.scale, d1.scale);
    s.undo(false);
    assert_eq!(at(&s), was);
    // Turned around their common centre, (64, 0) of the two: a quarter, then a half, of one drag.
    s.group_shift(true, &both, [0.0; 3], std::f32::consts::FRAC_PI_2, true, [1.0; 3], 1.0);
    let (d, u) = full(&s);
    let (mx, my) = ((d0.x + u0.x) / 2.0, (d0.y + u0.y) / 2.0);
    assert!((d.x - mx).abs() < 1e-3 && (d.y - (my + d0.x - mx)).abs() < 1e-3 && (u.y - (my + u0.x - mx)).abs() < 1e-3, "{d:?} {u:?}");
    s.group_shift(false, &both, [0.0; 3], std::f32::consts::PI, true, [1.0; 3], 1.0);
    let (d, u) = full(&s);
    assert!((d.x - u0.x).abs() < 1e-3 && (u.x - d0.x).abs() < 1e-3 && d.z == d0.z && (d.angle - (d0.angle + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU)).abs() < 1e-5);
    s.stroke_end();
    s.undo(false);
    assert_eq!(at(&s), was);
    // Scaled around it: twice as far apart along x, the doodad (facing 270) along the map's x too, as the game scales it, its height its own.
    s.group_shift(true, &both, [0.0; 3], 0.0, true, [2.0, 1.0, 3.0], 1.0);
    let (d, u) = full(&s);
    assert!((d.x - (mx + (d0.x - mx) * 2.0)).abs() < 1e-3 && (u.x - (mx + (u0.x - mx) * 2.0)).abs() < 1e-3 && d.y == d0.y && d.z == d0.z, "{d:?} {u:?}");
    assert!((d.scale[0] - d0.scale[0] * 2.0).abs() < 1e-5 && (d.scale[1] - d0.scale[1]).abs() < 1e-5 && d.scale[2] == d0.scale[2] * 3.0 && u.scale == u0.scale);
    s.stroke_end();
    s.undo(false);
    assert_eq!(at(&s), was);
    // Turned in a drag of two steps: one undo.
    s.group_shift(true, &both, [0.0; 3], 1.0, false, [1.0; 3], 1.0);
    s.group_shift(false, &both, [0.0; 3], 1.0, false, [1.0; 3], 1.0);
    s.stroke_end();
    s.undo(false);
    assert_eq!(at(&s).0[0].1, 270f32.to_radians());
    s.group_shift(true, &both, [0.0; 3], std::f32::consts::FRAC_PI_2, false, [1.0; 3], 1.0);
    assert!(at(&s).0[0].1.abs() < 1e-5 && at(&s).1[0].1.abs() < 1e-5);
    // A long one turned by a quarter stays as long: the scale is the map's axes'.
    s.thing_set(&[(0, 0)], "scale_x", 3.0);
    s.rotate(0, 0, std::f32::consts::FRAC_PI_2);
    assert_eq!(full(&s).0.scale, [1.0, 3.0, 1.0]);
    s.thing_set(&[(0, 0)], "facing", 180.0);
    assert_eq!(full(&s).0.scale, [3.0, 1.0, 1.0].map(|v| v), "{}", full(&s).0.angle);
    s.group_shift(true, &[(0, 0)], [0.0; 3], 1.0, false, [1.0; 3], 1.0);
    s.group_shift(false, &[(0, 0)], [0.0; 3], -std::f32::consts::FRAC_PI_2, false, [1.0; 3], 1.0);
    s.stroke_end();
    assert_eq!(full(&s).0.scale, [1.0, 3.0, 1.0]);
    for _ in 0..4 {
        s.undo(false);
    }
    assert_eq!((full(&s).0.scale, at(&s).0[0].1.abs() < 1e-5), ([1.0; 3], true));
    // Copied, pasted with their middle (192) at 64: each as far from it.
    s.copy(&both, None);
    let msgs = s.paste([1.5, 0.5, 10.0], down, Meet::Blocked, 0.0);
    assert!(matches!(msgs.last(), Some(ServerMsg::Pasted(t)) if t == &[(0, 1), (1, 1)]), "{msgs:?}");
    assert_eq!((at(&s).0[1].0, at(&s).1[1].0), (0.0, 128.0));
    // Stamped turned a quarter: around their middle, each facing a quarter more.
    let msgs = s.paste([1.5, 1.0, 10.0], down, Meet::Ignored, std::f32::consts::FRAC_PI_2);
    assert!(matches!(msgs.last(), Some(ServerMsg::Pasted(t)) if t == &[(0, 2), (1, 2)]), "{msgs:?}");
    let (d, u) = (&s.placed.doodads.as_ref().unwrap().doodads[2].placement, &s.placed.units.as_ref().unwrap().units[2].placement);
    assert!((d.x - u.x).abs() < 1e-3 && (u.y - d.y - 128.0).abs() < 1e-3, "{d:?} {u:?}");
    assert!((d.angle - std::f32::consts::FRAC_PI_2).abs() < 1e-5 && (u.angle - std::f32::consts::FRAC_PI_2).abs() < 1e-5);
    s.undo(false);
    // All four taken away at once, one undo brings them back.
    s.group_delete(&[(0, 0), (1, 0), (0, 1), (1, 1)]);
    assert_eq!((at(&s).0.len(), at(&s).1.len()), (0, 0));
    s.undo(false);
    assert_eq!((at(&s).0.len(), at(&s).1.len()), (2, 2));
}

#[test]
fn groups_of_things_kept_by_their_numbers_beside_wc3_bni_a_deleted_one_in_it_again_by_undo() {
    let dir = TestDir::new("session-groups");
    dir.write("wc3.bni", b"[map]\nroot=map\n");
    dir.write("map/war3map.w3e", &testdir::terrain());
    dir.write("map/Doodads/Doodads.slk", &testdir::slk(&[&["doodID", "file", "numVar"], &["LTrc", "Doodads\\Rock", "1"]]));
    let mut s = Session::open(dir.path()).unwrap();
    s.draw();
    let down = [0.0, 0.0, -1.0];
    s.place_step(true, Meet::Ignored, 0, "LTrc", 0, Default::default(), &Default::default(), [0.5, 0.5, 10.0], down);
    s.place_step(true, Meet::Ignored, 0, "LTrc", 0, Default::default(), &Default::default(), [1.5, 0.5, 10.0], down);
    s.place_step(true, Meet::Ignored, 2, "hfoo", 0, Default::default(), &Default::default(), [2.0, 1.0, 10.0], down);
    let groups = |msgs: &[ServerMsg]| msgs.iter().find_map(|m| if let ServerMsg::Groups(g) = m { Some(g.clone()) } else { None }).unwrap();
    // A new one of a doodad and the footman; the name a section holds.
    let g = groups(&s.group_edit_named(0, 0, "Tower [north]", &[(0, 1), (1, 0), (1, 0)]));
    assert_eq!((g[0].name.as_str(), g[0].things.clone(), g[0].missing), ("Tower north", vec![(0, 1), (1, 0)], 0));
    let file = dir.path().join("groups.bni");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "[Tower north]\ndoodads=1\nunits=0\n", "no comment, the sections alone");
    // The other doodad added, the footman taken out.
    s.group_edit_named(1, 0, "", &[(0, 0)]);
    let g = groups(&s.group_edit_named(2, 0, "", &[(1, 0)]));
    assert_eq!(g[0].things, vec![(0, 1), (0, 0)]);
    // The first doodad deleted: the other one's index moves, it's still in it, the deleted one counted; undo: in it again.
    let g = groups(&s.delete(0, 0));
    assert_eq!((g[0].things.clone(), g[0].missing), (vec![(0, 0)], 1));
    let g = groups(&s.undo(false));
    assert_eq!((g[0].things.len(), g[0].missing), (2, 0));
    save(&mut s);
    // Read again as the map opens; a second of the same name numbered; renamed; deleted.
    let mut s = Session::open(dir.path()).unwrap();
    s.draw();
    let ServerMsg::Groups(g) = s.groups_msg() else { panic!() };
    assert_eq!(g[0].things.len(), 2);
    let g = groups(&s.group_edit_named(0, 0, "tower NORTH", &[(1, 0)]));
    assert_eq!(g[1].name, "tower NORTH 2");
    let g = groups(&s.group_edit_named(3, 1, "Wall", &[]));
    assert_eq!(g[1].name, "Wall");
    s.group_edit_named(4, 0, "", &[]);
    let g = groups(&s.group_edit_named(4, 0, "", &[]));
    assert!(g.is_empty());
    assert!(!file.exists(), "no group left, no file");
    // Nothing of the map changed: nothing to save.
    assert!(!s.state(String::new()).dirty);
}

#[test]
fn gameplay_constants_the_games_or_the_maps_own_set_checked_undone_saved_and_off_again() {
    let dir = TestDir::new("session-constants");
    dir.write("wc3.bni", b"[map]\nroot=map\n");
    dir.write("map/war3map.w3e", &testdir::terrain());
    dir.write(
        "map/Units/MiscMetaData.slk",
        &testdir::slk(&[
            &["ID", "field", "section", "displayName", "type", "minVal", "maxVal"],
            &["mhel", "MaxHeroLevel", "Misc", "WESTRING_MHEL", "int", "1", "10000"],
            &["gexp", "GlobalExperience", "Misc", "WESTRING_GEXP", "bool", "", ""],
            &["twn1", "DependencyOr", "TWN1", "WESTRING_TWN1", "unitList", "", ""],
        ]),
    );
    dir.write("map/Units/MiscData.txt", b"[Misc]\nMaxHeroLevel=5\nGlobalExperience=1\n");
    dir.write("map/Units/MiscGame.txt", b"[Misc]\nMaxHeroLevel=10\n");
    dir.write("map/Units/ItemFunc.txt", b"[TWN1]\nDependencyOr=htow,ogre\n");
    dir.write("map/UI/WorldEditStrings.txt", b"[WorldEditStrings]\nWESTRING_MHEL=Hero Maximum Level\n");
    let mut s = Session::open(dir.path()).unwrap();
    s.draw();
    let fields = |s: &mut Session| match s.constants_msg(crate::constants::Book::Misc) {
        ServerMsg::Constants { custom, fields, .. } => (custom, fields),
        m => panic!("{m:?}"),
    };
    let said = |msgs: &[ServerMsg]| msgs.iter().rev().find_map(|m| if let ServerMsg::State(st) = m { Some(st.message.clone()) } else { None }).unwrap();
    // The game's: MiscGame.txt over MiscData.txt; named as World Editor names them.
    let (custom, f) = fields(&mut s);
    assert!(!custom);
    assert_eq!((f[0].name.as_str(), f[0].value.as_str(), f[0].game.as_str(), f[1].value.as_str(), f[2].value.as_str()), ("Hero Maximum Level", "10", "10", "1", "htow,ogre"));
    // Set: the map's own, the key changed alone; out of its limits said.
    assert_eq!(said(&s.constant_set(crate::constants::Book::Misc, "mhel", "25")), "");
    assert!(said(&s.constant_set(crate::constants::Book::Misc, "mhel", "0")).contains("1 at least"));
    assert_eq!(said(&s.constant_set(crate::constants::Book::Misc, "twn1", "htow, ogre, etol")), "");
    assert_eq!(s.placed.books[0].as_deref(), Some("[Misc]\r\nMaxHeroLevel=25\r\n\r\n[TWN1]\r\nDependencyOr=htow,ogre,etol\r\n"));
    let (custom, f) = fields(&mut s);
    assert!(custom && f[0].value == "25" && f[0].game == "10");
    // The game's value again: its line out.
    s.constant_set(crate::constants::Book::Misc, "twn1", "htow,ogre");
    assert_eq!(s.placed.books[0].as_deref(), Some("[Misc]\r\nMaxHeroLevel=25\r\n\r\n[TWN1]\r\n"));
    s.undo(false);
    assert!(s.placed.books[0].as_deref().unwrap().contains("etol"));
    // Saved into the map's root; off again: the file gone on the next save.
    let saved = save(&mut s);
    assert!(said(&saved).contains("war3mapMisc.txt"), "{saved:?}");
    assert!(std::fs::read_to_string(dir.path().join("map/war3mapMisc.txt")).unwrap().contains("MaxHeroLevel=25"));
    s.constant_set(crate::constants::Book::Misc, "custom", "0");
    assert!(!fields(&mut s).0 && fields(&mut s).1[0].value == "10");
    let saved = save(&mut s);
    assert!(said(&saved).contains("removed"), "{saved:?}");
    assert!(!dir.path().join("map/war3mapMisc.txt").exists());
}

#[test]
fn the_game_interface_its_strings_sections_and_the_maps_strings() {
    let dir = TestDir::new("session-skin");
    dir.write("wc3.bni", b"[map]\nroot=map\n");
    dir.write("map/war3map.w3e", &testdir::terrain());
    dir.write(
        "map/UI/SkinMetaData.slk",
        &testdir::slk(&[
            &["ID", "field", "section", "displayName", "type"],
            &["c003", "LumberIcon", "CustomSkin", "WESTRING_C003", "icon"],
            &["f001", "GOLD", "FrameDef", "WESTRING_F001", "string"],
            &["e001", "Emptycontrolgroup", "Errors", "WESTRING_E001", "string"],
        ]),
    );
    dir.write("map/UI/war3skins.txt", b"[Human]\nLumberIcon=Human.blp\n[Default]\nLumberIcon=Default.blp\n");
    dir.write("map/UI/FrameDef/FrameDef.toc", b"UI\\FrameDef\\GlobalStrings.fdf\r\n");
    dir.write("map/UI/FrameDef/GlobalStrings.fdf", b"StringList {\n    GOLD \"Gold\",\n}\n");
    dir.write("map/Units/CommandStrings.txt", b"[Errors]\nEmptycontrolgroup=Unable to form an empty control group.\n");
    // The map's: its gold a string of its own.
    dir.write("map/war3mapSkin.txt", b"[FrameDef]\r\nGOLD=TRIGSTR_001\r\n");
    dir.write("map/war3map.wts", b"STRING 1\r\n{\r\nTreasure\r\n}\r\n");
    let mut s = Session::open(dir.path()).unwrap();
    s.draw();
    let skin = crate::constants::Book::Skin;
    let fields = |s: &mut Session| match s.constants_msg(skin) {
        ServerMsg::Constants { book: 1, custom, fields } => (custom, fields.into_iter().map(|f| (f.value, f.game)).collect::<Vec<_>>()),
        m => panic!("{m:?}"),
    };
    // The race skins' Human over Default; the frames' strings; the errors.
    assert_eq!(
        fields(&mut s),
        (true, vec![("Human.blp".into(), "Human.blp".into()), ("Treasure".into(), "Gold".into()), ("Unable to form an empty control group.".into(), "Unable to form an empty control group.".into())])
    );
    // A string of the map's: the string set, the file as it was.
    s.constant_set(skin, "f001", "Riches");
    assert!(s.placed.strings.as_ref().unwrap().0.contains("Riches"));
    assert_eq!(s.placed.books[1].as_deref(), Some("[FrameDef]\r\nGOLD=TRIGSTR_001\r\n"));
    assert_eq!(fields(&mut s).1[1].0, "Riches");
    // Another: on its line, in its section.
    s.constant_set(skin, "c003", "ReplaceableTextures\\CommandButtons\\BTNAnkh.blp");
    assert_eq!(s.placed.books[1].as_deref(), Some("[FrameDef]\r\nGOLD=TRIGSTR_001\r\n\r\n[CustomSkin]\r\nLumberIcon=ReplaceableTextures\\CommandButtons\\BTNAnkh.blp\r\n"));
    let saved = save(&mut s);
    assert!(saved.iter().any(|m| matches!(m, ServerMsg::State(st) if st.message.contains("war3mapSkin.txt") && st.message.contains("war3map.wts"))), "{saved:?}");
}

#[test]
fn a_kinds_object_data_exported_its_strings_as_text_and_imported_in_place_of_the_maps() {
    let dir = TestDir::new("session-object-export");
    dir.write("wc3.bni", b"[map]\nroot=map\n");
    dir.write("map/war3map.w3e", &testdir::terrain());
    dir.write("map/Units/UnitMetaData.slk", &testdir::slk(&[&["ID", "field", "slk", "type", "category"], &["unam", "Name", "Profile", "string", "text"]]));
    dir.write("map/Units/UnitData.slk", &testdir::slk(&[&["unitID", "race"], &["hfoo", "human"]]));
    dir.write("map/war3map.wts", b"STRING 7\n{\nKnight of the Map\n}\n");
    let mut data = w3abdhqtu_rs::ObjectData::new(w3abdhqtu_rs::Kind::Unit);
    data.version = 2;
    crate::objdata::set(&mut data, parser_rs::bin::Rawcode(*b"hfoo"), parser_rs::bin::Rawcode(*b"unam"), 0, 0, Some(w3abdhqtu_rs::Value::Str("TRIGSTR_007".into())));
    dir.write("map/war3map.w3u", &data.to_bytes().unwrap());
    let mut s = Session::open(dir.path()).unwrap();
    s.draw();
    let said = |msgs: &[ServerMsg]| msgs.iter().rev().find_map(|m| if let ServerMsg::State(st) = m { Some(st.message.clone()) } else { None }).unwrap();
    // Exported: the string's text in it.
    let out = dir.path().join("units.w3u");
    assert!(said(&s.objects_export(0, out.to_str().unwrap())).contains("Exported 1 changed and 0 custom"));
    let back = w3abdhqtu_rs::parse(&std::fs::read(&out).unwrap(), w3abdhqtu_rs::Kind::Unit).unwrap();
    assert_eq!(back.originals[0].mods().map(|m| m.value.clone()).collect::<Vec<_>>(), [w3abdhqtu_rs::Value::Str("Knight of the Map".into())]);
    // Another's imported in place of the map's: a custom one; an undo.
    let mut other = w3abdhqtu_rs::ObjectData::new(w3abdhqtu_rs::Kind::Unit);
    other.version = 2;
    other.customs.push(w3abdhqtu_rs::Object { base: parser_rs::bin::Rawcode(*b"hfoo"), id: parser_rs::bin::Rawcode(*b"h00A"), sets: vec![w3abdhqtu_rs::Set { flags: 0, mods: Vec::new() }] });
    let from = dir.path().join("other.w3u");
    std::fs::write(&from, other.to_bytes().unwrap()).unwrap();
    assert!(said(&s.objects_import(0, from.to_str().unwrap())).contains("Imported 0 changed and 1 custom"));
    let now = &s.placed.objects[&w3abdhqtu_rs::Kind::Unit];
    assert!(now.originals.is_empty() && now.customs[0].id == parser_rs::bin::Rawcode(*b"h00A"));
    s.undo(false);
    assert_eq!(s.placed.objects[&w3abdhqtu_rs::Kind::Unit].originals.len(), 1);
    // A file that isn't one said, nothing changed.
    std::fs::write(&from, b"nonsense").unwrap();
    assert!(said(&s.objects_import(0, from.to_str().unwrap())).starts_with("Not imported"));
}

/// The minimap's picture beside World Editor's in Blizzard's melee maps
/// (`MAPS`, `WC3_GAME`): each pixel's colour off by 19 of 255 on
/// average (the ground's colours World Editor's own, its water by depth
/// as ours). A measure, kept from getting worse.
#[test]
#[ignore]
fn minimap_pictures_near_world_editors_in_blizzards_maps() {
    let (Ok(dir), Ok(game)) = (std::env::var("MAPS"), std::env::var("WC3_GAME")) else { return };
    let mut maps: Vec<_> = std::fs::read_dir(dir).unwrap().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "w3x" || e == "w3m")).collect();
    maps.sort();
    let (mut sum, mut n) = (0.0, 0);
    for map in maps {
        let t = TestDir::new("pictures-all");
        t.write("wc3.bni", format!("[project]\ngame=\"{game}\"\n\n[map]\nroot=\"{}\"\n", map.display()).as_bytes());
        let Ok(mut s) = Session::open(t.path()) else { continue };
        let Some((theirs, _)) = s.game.read("war3mapMap.blp") else { continue };
        s.draw();
        let (ours, theirs) = (wc3_server::texture::decode(&s.minimap_blp().unwrap()), wc3_server::texture::decode(&theirs));
        let (a, b) = (&ours.mips[0].rgba, &theirs.mips[0].rgba);
        if a.len() != b.len() {
            continue;
        }
        let off: f64 = a.chunks_exact(4).zip(b.chunks_exact(4)).map(|(p, q)| (0..3).map(|k| (p[k] as f64 - q[k] as f64).abs()).sum::<f64>() / 3.0).sum::<f64>() / (a.len() / 4) as f64;
        sum += off;
        n += 1;
    }
    let mean = sum / n.max(1) as f64;
    println!("{n} maps: off by {mean:.1} of 255 on average");
    assert!(n > 100 && mean <= 19.5, "{mean}");
}


#[test]
fn a_file_none_of_the_roots_has_is_saved_where_the_editor_says() {
    let dir = TestDir::new("session-missing");
    dir.write("wc3.bni", b"[map]\nroot=map\nroot=over\n");
    dir.write("map/war3map.w3e", &testdir::terrain());
    std::fs::create_dir_all(dir.path().join("over")).unwrap();
    let mut s = Session::open(dir.path()).unwrap();
    s.draw();
    let down = [0.0, 0.0, -1.0];
    s.region_drag(true, 0, -1, ([0.0, 0.0, 9.0], down), ([0.5, 0.5, 9.0], down));
    s.stroke_end();
    // No root has war3map.w3r: not written anywhere, asked where.
    let msgs = s.save();
    let missing = msgs.iter().find_map(|m| if let ServerMsg::Missing(rows) = m { Some(rows.clone()) } else { None }).expect("asked");
    let root = |r: &str| dir.path().join(r).display().to_string();
    assert!(missing.contains(&("save".into(), "war3map.w3r".into())), "{missing:?}");
    assert_eq!(missing.iter().filter(|(w, _)| w == "root").map(|(_, r)| r.clone()).collect::<Vec<_>>(), [root("map"), root("over")]);
    assert!(!dir.path().join("map/war3map.w3r").exists() && !dir.path().join("over/war3map.w3r").exists());
    assert!(matches!(msgs.last(), Some(ServerMsg::State(st)) if st.dirty));
    // Into the first root, as the editor said.
    let msgs = s.save_into(dir.path().join("map"));
    assert!(!msgs.iter().any(|m| matches!(m, ServerMsg::Missing(_))));
    assert!(dir.path().join("map/war3map.w3r").exists());
    assert!(matches!(msgs.last(), Some(ServerMsg::State(st)) if !st.dirty), "{:?}", msgs.last());
}

/// The game's tables are the map's data set's, followed as the map's info
/// names another (not saved yet), undone with it, or changes on disk.
#[test]
fn the_games_tables_are_the_maps_data_sets() {
    let dir = TestDir::new("session-data-set");
    dir.write("wc3.bni", b"[project]\ngame=wc3\n\n[map]\nroot=map\n");
    dir.write("map/war3map.w3e", &testdir::terrain());
    let mut info = w3i_rs::Info { version: 25, ..Default::default() };
    dir.write("map/war3map.w3i", &info.to_bytes().unwrap());
    dir.write("wc3/Units/UnitMetaData.slk", &testdir::slk(&[&["ID", "field", "slk", "type", "category", "useItem", "useUnit", "useHero", "useBuilding"], &["uhpm", "HP", "UnitBalance", "int", "stats", "0", "1", "1", "1"], &["unam", "Name", "Profile", "string", "text", "1", "1", "1", "1"]]));
    dir.write("wc3/Units/UnitData.slk", &testdir::slk(&[&["unitID", "race"], &["hfoo", "human"]]));
    dir.write("wc3/Units/UnitBalance.slk", &testdir::slk(&[&["unitBalanceID", "HP"], &["hfoo", "420"]]));
    dir.write("wc3/Units/HumanUnitStrings.txt", b"[hfoo]\nName=Latest\n");
    dir.write("wc3/Custom_V1/Units/UnitBalance.slk", &testdir::slk(&[&["unitBalanceID", "HP"], &["hfoo", "400"]]));
    dir.write("wc3/Custom_V1/Units/HumanUnitStrings.txt", b"[hfoo]\nName=Custom\n");
    let mut s = Session::open(dir.path()).unwrap();
    s.draw();
    let shown = |s: &mut Session| {
        let ServerMsg::ObjectFields(f) = s.object_fields(0, "hfoo") else { panic!() };
        let v = |id: &str| f.fields.iter().find(|r| r.field == id).unwrap_or_else(|| panic!("{id}: {f:?}")).value.clone();
        let ServerMsg::ObjectList(l) = s.object_list(0) else { panic!() };
        (v("uhpm"), v("unam"), l.objects[0].1.clone(), s.types.as_ref().unwrap().get(w3abdhqtu_rs::Kind::Unit, "hfoo", "HP").unwrap().to_string(), s.names.objects.of[&w3abdhqtu_rs::Kind::Unit]["hfoo"].name.clone())
    };
    let all = |hp: &str, name: &str| (hp.to_string(), name.to_string(), name.to_string(), hp.to_string(), name.to_string());
    assert_eq!(shown(&mut s), all("400", "Custom"));
    let out = s.info_set("game_data_set", "2");
    assert!(out.iter().any(|m| matches!(m, ServerMsg::ObjectList(l) if l.kind == 0 && l.objects[0].1 == "Latest")), "{out:?}");
    assert_eq!(shown(&mut s), all("420", "Latest"));
    s.undo(false);
    assert_eq!(shown(&mut s), all("400", "Custom"));
    // A melee map's (its flag), and what the map changes still over it.
    s.object_set(0, "hfoo", "uhpm", 0, 0, "999");
    s.info_set("flags", "4");
    assert_eq!(shown(&mut s), ("999".into(), "Latest".into(), "Latest".into(), "999".into(), "Latest".into()));
    s.undo(false);
    s.undo(false);
    let out = s.info_set("author", "me");
    assert!(!out.iter().any(|m| matches!(m, ServerMsg::ObjectList(_))), "the same set: nothing read again");
    s.undo(false);
    // Saved by another program.
    s.edits.dirty.info = false;
    info.game_data_set = 2;
    dir.write("map/war3map.w3i", &info.to_bytes().unwrap());
    s.disk_changed(&[dir.path().join("map/war3map.w3i")]);
    assert_eq!(shown(&mut s), all("420", "Latest"));
}

/// The tileset's archive (`N.mpq` in War3x.mpq: its cliffs, water, splats)
/// follows the map's tileset as it's changed, undone, changed on disk.
#[test]
fn the_tilesets_archive_is_the_maps_tilesets() {
    use storm_rs::archive::MpqArchiveBuilder;
    let dir = TestDir::new("session-tileset-archive");
    dir.write("wc3.bni", b"[project]\ngame=wc3\n\n[map]\nroot=map\n");
    dir.write("map/war3map.w3e", &testdir::terrain());
    let mut info = w3i_rs::Info { version: 25, tileset: b'L', ..Default::default() };
    dir.write("map/war3map.w3i", &info.to_bytes().unwrap());
    dir.write("wc3/TerrainArt/CliffTypes.slk", &testdir::slk(&[&["cliffID", "groundTile"], &["CLdi", "Ldrt"], &["CNdi", "Ndrt"]]));
    dir.write("wc3/TerrainArt/Terrain.slk", &testdir::slk(&[&["tileID", "dir", "file"], &["Ldrt", "TerrainArt", "Dirt"], &["Ndrt", "TerrainArt", "Dirt"]]));
    let cliff = "ReplaceableTextures\\Cliff\\Cliff0.blp";
    let mut outer = MpqArchiveBuilder::new(dir.path().join("wc3/War3x.mpq")).add_file(cliff, b"base".to_vec());
    for (name, art) in [("L.mpq", "summer"), ("N.mpq", "northrend")] {
        let at = dir.path().join(name);
        MpqArchiveBuilder::new(&at).add_file(cliff, art.as_bytes().to_vec()).build().unwrap();
        outer = outer.add_file_with_flags(name, std::fs::read(&at).unwrap(), storm_rs::MPQ_FILE_EXISTS);
    }
    outer.build().unwrap();
    let mut s = Session::open(dir.path()).unwrap();
    s.draw();
    let art = |s: &Session| String::from_utf8(s.game.read(cliff).unwrap().0).unwrap();
    assert_eq!(art(&s), "summer");
    let msgs = s.set_tiles(&["Ndrt".to_string()], &[0], b'N');
    assert_eq!((art(&s).as_str(), s.tileset.letter, s.info.as_ref().unwrap().tileset), ("northrend", b'N', b'N'), "{:?}", msgs.last());
    assert!(msgs.iter().any(|m| matches!(m, ServerMsg::Water(_))));
    s.undo(false);
    assert_eq!((art(&s).as_str(), s.tileset.letter), ("summer", b'L'));
    s.undo(true);
    assert_eq!(art(&s), "northrend");
    s.undo(false);
    // Saved by another program: the info alone says it, as in the game.
    s.edits.dirty = Default::default();
    info.tileset = b'N';
    dir.write("map/war3map.w3i", &info.to_bytes().unwrap());
    let msgs = s.disk_changed(&[dir.path().join("map/war3map.w3i")]);
    assert_eq!(art(&s), "northrend");
    assert!(msgs.iter().any(|m| matches!(m, ServerMsg::Cliffs(_))));
}

#[test]
fn buildings_on_the_grid_and_not_on_each_other() {
    let dir = TestDir::new("session-grid");
    dir.write("wc3.bni", b"[map]\nroot=map\n");
    // 9 by 9 points of flat dry ground; its corner at (-512, -512).
    let mut t = w3e_rs::parse(&testdir::terrain()).unwrap();
    let plain = t.points[0].clone();
    (t.width, t.height, t.offset_x, t.offset_y) = (9, 9, -512.0, -512.0);
    t.points = vec![plain; 81];
    // The top right cell out of the map's bounds.
    t.points[7 * 9 + 7].set_edge(true);
    dir.write("map/war3map.w3e", &t.to_bytes().unwrap());
    dir.write("map/Units/UnitData.slk", &testdir::slk(&[&["unitID", "pathTex"], &["hhou", "Four.tga"], &["htow", "Six.tga"], &["hfoo", "_"]]));
    dir.write("map/Units/UnitBalance.slk", &testdir::slk(&[&["unitBalanceID", "isbldg", "preventPlace"], &["hhou", "1", "unbuildable"], &["htow", "1", "_"], &["hfoo", "0", "_"]]));
    dir.write("map/Doodads/Doodads.slk", &testdir::slk(&[&["doodID", "file", "numVar", "pathTex"], &["LTrc", "Doodads\\Rock", "1", "Four.tga"]]));
    dir.write("map/Four.tga", &testdir::tga(4, 4, |_, _| [255; 4]));
    dir.write("map/Six.tga", &testdir::tga(6, 6, |_, _| [255; 4]));
    let mut s = Session::open(dir.path()).unwrap();
    s.draw();
    let down = [0.0, 0.0, -1.0];
    let ray = |x: f32, y: f32| [(x + 512.0) / 128.0, (y + 512.0) / 128.0, 10.0];
    let said = |m: &[ServerMsg]| m.iter().rev().find_map(|m| if let ServerMsg::State(st) = m { Some(st.message.clone()) } else { None }).unwrap();
    let at = |s: &Session| s.placed.units.as_ref().unwrap().units.iter().map(|u| (u.placement.x, u.placement.y)).collect::<Vec<_>>();
    // Four cells a side: on a line of 64; six: between two.
    s.place_step(true, Meet::Blocked, 2, "hhou", 0, Default::default(), &Default::default(), ray(20.0, -40.0), down);
    s.place_step(true, Meet::Blocked, 2, "htow", 0, Default::default(), &Default::default(), ray(-250.0, 10.0), down);
    assert_eq!(at(&s), [(0.0, -64.0), (-224.0, 32.0)]);
    // On another, on the map's edge: refused, said, nothing to undo of it.
    assert!(said(&s.place_step(true, Meet::Blocked, 2, "hhou", 0, Default::default(), &Default::default(), ray(70.0, -60.0), down)).contains("building is in the way"));
    assert!(said(&s.place_step(true, Meet::Blocked, 2, "hhou", 0, Default::default(), &Default::default(), ray(450.0, 450.0), down)).contains("ground"));
    let n = at(&s).len();
    assert_eq!(n, 2);
    // Collisions off: it does.
    for at in [ray(70.0, -60.0), ray(450.0, 450.0)] {
        assert_eq!(said(&s.place_step(true, Meet::Ignored, 2, "hhou", 0, Default::default(), &Default::default(), at, down)), "");
        s.stroke_end();
        s.undo(false);
    }
    // Side by side it stands; a unit anywhere.
    s.place_step(true, Meet::Blocked, 2, "hhou", 0, Default::default(), &Default::default(), ray(130.0, -60.0), down);
    s.place_step(true, Meet::Blocked, 2, "hfoo", 0, Default::default(), &Default::default(), ray(301.0, 7.0), down);
    assert_eq!(at(&s)[n..], [(128.0, -64.0), (301.0, 7.0)]);
    // Dragged with the footman over the first house: they stay where there
    // last was room, and past it go on; the footman as far as the house.
    let both = [(1, n as u32), (1, n as u32 + 1)];
    s.group_move(true, &both, ray(128.0, -64.0), down, Meet::Blocked, false);
    s.group_move(false, &both, ray(200.0, -64.0), down, Meet::Blocked, false);
    assert_eq!(at(&s)[n..], [(192.0, -64.0), (365.0, 7.0)]);
    assert!(said(&s.group_move(false, &both, ray(60.0, -64.0), down, Meet::Blocked, false)).contains("building is in the way"));
    assert_eq!(at(&s)[n..], [(192.0, -64.0), (365.0, 7.0)]);
    s.group_move(false, &both, ray(128.0, 70.0), down, Meet::Blocked, false);
    assert_eq!(at(&s)[n..], [(128.0, 64.0), (301.0, 135.0)]);
    s.stroke_end();
    s.undo(false);
    assert_eq!(at(&s)[n..], [(128.0, -64.0), (301.0, 7.0)]);
    // A doodad with a footprint: on the grid, not on a building; nor a
    // building on it.
    assert!(said(&s.place_step(true, Meet::Blocked, 0, "LTrc", 0, Default::default(), &Default::default(), ray(0.0, -64.0), down)).contains("building"));
    s.place_step(true, Meet::Blocked, 0, "LTrc", 0, Default::default(), &Default::default(), ray(10.0, 180.0), down);
    let d = &s.placed.doodads.as_ref().unwrap().doodads;
    assert_eq!((d.len(), d[0].placement.x, d[0].placement.y), (1, 0.0, 192.0));
    assert!(said(&s.place_step(true, Meet::Blocked, 2, "hhou", 0, Default::default(), &Default::default(), ray(0.0, 192.0), down)).contains("doodad"));
    // Pasted where it's taken: refused; where it's free, on the grid.
    s.copy(&[(1, 0)], None);
    let before = at(&s).len();
    assert!(said(&s.paste(ray(3.0, -60.0), down, Meet::Blocked, 0.0)).contains("building"));
    assert_eq!(at(&s).len(), before);
    s.paste(ray(3.0, -190.0), down, Meet::Blocked, 0.0);
    assert_eq!(at(&s)[before], (0.0, -192.0));
}

#[test]
fn a_start_location_put_moved_and_the_players_start_with_it() {
    let dir = TestDir::new("session-starts");
    dir.write("wc3.bni", b"[map]\nroot=map\n");
    crate::newmap::write(&dir.path().join("map"), &crate::newmap::NewMap::lordaeron(64, 64, false)).unwrap();
    let mut s = Session::open(dir.path()).unwrap();
    s.draw();
    assert!(s.object_palette().iter().any(|e| (e.kind, e.id.as_str()) == (2, "sloc")));
    let down = [0.0, 0.0, -1.0];
    let ray = |x: f32, y: f32| [(x + 4096.0) / 128.0, (y + 4096.0) / 128.0, 10.0];
    let starts = |s: &Session| s.placed.units.as_ref().unwrap().units.iter().map(|u| (u.player, u.placement.x, u.placement.y)).collect::<Vec<_>>();
    let players = |s: &Session| s.info.as_ref().unwrap().players.iter().map(|p| (p.number as u32, p.start_x, p.start_y)).collect::<Vec<_>>();
    let said = |m: &[ServerMsg]| m.iter().rev().find_map(|m| if let ServerMsg::State(st) = m { Some(st.message.clone()) } else { None }).unwrap();
    // A new map's: Player 1's, in the middle.
    assert_eq!((starts(&s), players(&s)), (vec![(0, 0.0, -256.0)], vec![(0, 0.0, -256.0)]));
    // Player 1's put elsewhere: the one it has, moved.
    s.place_step(true, Meet::Blocked, 2, "sloc", 0, Default::default(), &Default::default(), ray(500.0, 10.0), down);
    assert_eq!((starts(&s), players(&s)), (vec![(0, 512.0, 0.0)], vec![(0, 512.0, 0.0)]));
    // Player 3's: a new one, the player with it; one undo.
    assert!(said(&s.place_step(true, Meet::Blocked, 2, "sloc", 2, Default::default(), &Default::default(), ray(-640.0, 128.0), down)).contains("Player 3"));
    assert_eq!((starts(&s).len(), players(&s)), (2, vec![(0, 512.0, 0.0), (2, -640.0, 128.0)]));
    s.undo(false);
    assert_eq!((starts(&s).len(), players(&s).len()), (1, 1));
    s.undo(true);
    assert_eq!((starts(&s).len(), players(&s).len()), (2, 2));
    // Dragged: the player starts there, once undone where it did.
    s.group_move(true, &[(1, 1)], ray(-640.0, 128.0), down, Meet::Blocked, false);
    s.group_move(false, &[(1, 1)], ray(-512.0, 128.0), down, Meet::Blocked, false);
    s.stroke_end();
    assert_eq!(players(&s)[1], (2, -512.0, 128.0));
    s.undo(false);
    assert_eq!(players(&s)[1], (2, -640.0, 128.0));
    // Not a neutral player's.
    assert!(said(&s.place_step(true, Meet::Blocked, 2, "sloc", 15, Default::default(), &Default::default(), ray(0.0, 0.0), down)).contains("Player 1 to 12"));
    assert_eq!(starts(&s).len(), 2);
    save(&mut s);
    let info = w3i_rs::parse(&std::fs::read(dir.path().join("map/war3map.w3i")).unwrap()).unwrap();
    assert_eq!((info.players[1].number, info.players[1].start_x), (2, -640.0));
}

/// As worldedit.exe 0x5395F0: `fixedRot` kept however it's turned, by
/// quarters with a pathing texture that isn't the same all round, and the
/// place on the grid then; the game draws destructables so whatever's in
/// the file.
#[test]
fn things_turn_only_as_their_type_lets_them() {
    let dir = TestDir::new("session-facing");
    dir.write("wc3.bni", b"[map]\nroot=map\n");
    let mut t = w3e_rs::parse(&testdir::terrain()).unwrap();
    let plain = t.points[0].clone();
    (t.width, t.height, t.offset_x, t.offset_y) = (17, 17, -1024.0, -1024.0);
    t.points = vec![plain; 17 * 17];
    dir.write("map/war3map.w3e", &t.to_bytes().unwrap());
    dir.write("map/Doodads/Doodads.slk", &testdir::slk(&[&["doodID", "file", "numVar", "fixedRot", "pathTex"], &["LTfl", "Doodads\\Flower", "1", "-1", "_"], &["LTho", "Doodads\\House", "1", "-1", "Long.tga"]]));
    dir.write("map/Units/DestructableData.slk", &testdir::slk(&[&["DestructableID", "file", "numVar", "fixedRot", "pathTex"], &["LTwl", "Doodads\\Wall", "1", "270", "Long.tga"]]));
    dir.write("map/Long.tga", &testdir::tga(6, 4, |_, _| [255; 4]));
    let mut s = Session::open(dir.path()).unwrap();
    s.draw();
    let down = [0.0, 0.0, -1.0];
    let ray = |x: f32, y: f32| [(x + 1024.0) / 128.0, (y + 1024.0) / 128.0, 10.0];
    for (kind, id, x) in [(1, "LTwl", 0.0), (0, "LTho", 300.0), (0, "LTfl", -300.0)] {
        s.place_step(true, Meet::Ignored, kind, id, 0, Random::default(), &Default::default(), ray(x, 0.0), down);
        s.stroke_end();
    }
    let is = |s: &Session, i: usize| {
        let p = &s.placed.doodads.as_ref().unwrap().doodads[i].placement;
        (p.angle.to_degrees().round(), p.x, p.y)
    };
    let said = |m: &[ServerMsg]| m.iter().rev().find_map(|m| if let ServerMsg::State(st) = m { Some(st.message.clone()) } else { None }).unwrap();
    let step = 15f32.to_radians();
    let wall = is(&s, 0);
    let house = is(&s, 1);
    assert_eq!((wall.0, house.0), (270.0, 270.0));
    // The wall: not by a key, a drag, a number.
    assert!(said(&s.rotate(0, 0, step)).contains("can't be turned"));
    assert!(said(&s.group_shift(true, &[(0, 0)], [0.0; 3], 1.0, true, [1.0; 3], 1.0)).contains("can't be turned"));
    s.stroke_end();
    assert!(said(&s.thing_set(&[(0, 0)], "facing", 45.0)).contains("can't be turned"));
    assert_eq!(is(&s, 0), wall);
    // The house: a quarter a key, on the grid the other way; four are none.
    s.rotate(0, 1, step);
    let turned = is(&s, 1);
    assert_eq!(turned.0, 0.0);
    assert_ne!((turned.1, turned.2), (house.1, house.2), "the odd side is the other");
    (0..3).for_each(|_| drop(s.rotate(0, 1, step)));
    assert_eq!(is(&s, 1), house);
    s.thing_set(&[(0, 1)], "facing", 100.0);
    assert_eq!(is(&s, 1).0, 90.0);
    // Dragged round: from where it was at the first, by the nearest quarter.
    s.group_shift(true, &[(0, 1)], [0.0; 3], step, true, [1.0; 3], 1.0);
    assert_eq!(is(&s, 1).0, 90.0);
    s.group_shift(false, &[(0, 1)], [0.0; 3], 4.0 * step, true, [1.0; 3], 1.0);
    assert_eq!(is(&s, 1).0, 180.0);
    s.stroke_end();
    // The flower: anyhow.
    s.rotate(0, 2, step);
    assert_eq!(is(&s, 2).0, 285.0);
    // Stamped turned by 30: the wall and the house as they may.
    s.copy(&[(0, 0), (0, 1), (0, 2)], None);
    s.paste(ray(0.0, 500.0), down, Meet::Ignored, 30f32.to_radians());
    assert_eq!((is(&s, 3).0, is(&s, 4).0, is(&s, 5).0), (270.0, 180.0, 315.0));
    // One turned in the file all the same is drawn, and lies, as the game has it.
    s.placed.doodads.as_mut().unwrap().doodads[0].placement.angle = 0.0;
    let types = crate::types::Types::load(&s.game);
    assert_eq!(crate::pathing::Facings::default().at(&s.game, &types, "LTwl", 0.0).to_degrees().round(), 270.0);
    let lies = crate::pathing::destructables(&s.game, &s.terrain, &types, &s.placed);
    s.placed.doodads.as_mut().unwrap().doodads[0].placement.angle = 270f32.to_radians();
    assert_eq!(lies, crate::pathing::destructables(&s.game, &s.terrain, &types, &s.placed));
}

/// As worldedit.exe 0x5395F0: a destructable is on the grid even with no
/// pathing texture, a doodad only with one (a cliff's grid 128).
#[test]
fn destructables_are_always_on_the_grid() {
    let dir = TestDir::new("session-always-grid");
    dir.write("wc3.bni", b"[map]\nroot=map\n");
    let mut t = w3e_rs::parse(&testdir::terrain()).unwrap();
    let plain = t.points[0].clone();
    (t.width, t.height, t.offset_x, t.offset_y) = (17, 17, -1024.0, -1024.0);
    t.points = vec![plain; 17 * 17];
    dir.write("map/war3map.w3e", &t.to_bytes().unwrap());
    dir.write(
        "map/Doodads/Doodads.slk",
        &testdir::slk(&[&["doodID", "category", "file", "numVar", "pathTex"], &["LTfl", "E", "Doodads\\Flower", "1", "_"], &["LTcl", "C", "Doodads\\Cliff", "1", "Four.tga"], &["LTce", "C", "Doodads\\Arch", "1", "Eight.tga"]]),
    );
    dir.write("map/Units/DestructableData.slk", &testdir::slk(&[&["DestructableID", "file", "numVar", "pathTex"], &["LTwl", "Doodads\\Wall", "1", "_"]]));
    dir.write("map/Four.tga", &testdir::tga(4, 4, |_, _| [255; 4]));
    dir.write("map/Eight.tga", &testdir::tga(8, 8, |_, _| [255; 4]));
    let mut s = Session::open(dir.path()).unwrap();
    s.draw();
    let down = [0.0, 0.0, -1.0];
    let ray = |x: f32, y: f32| [(x + 1024.0) / 128.0, (y + 1024.0) / 128.0, 10.0];
    let at = |s: &Session| s.placed.doodads.as_ref().map_or(Vec::new(), |d| d.doodads.iter().map(|d| (d.placement.x, d.placement.y)).collect::<Vec<_>>());
    for (kind, id, x) in [(1, "LTwl", 10.0), (0, "LTfl", 210.0), (0, "LTcl", 410.0), (0, "LTce", 700.0)] {
        s.place_step(true, Meet::Blocked, kind, id, 0, Random::default(), &Default::default(), ray(x, 40.0), down);
        s.stroke_end();
    }
    assert_eq!(at(&s), [(0.0, 64.0), (210.0, 40.0)]);
    // The cliff's (special, `crate::specials`): by their cells, the middles at (448, 64) and (640, 0).
    assert_eq!(s.placed.doodads.as_ref().unwrap().specials.iter().map(|s| (s.x, s.y)).collect::<Vec<_>>(), [(11, 8), (12, 7)]);
    // Dragged: the wall by the grid, the flower anywhere.
    for (i, x) in [(0, 10.0), (1, 210.0)] {
        s.group_move(true, &[(0, i)], ray(x, 40.0), down, Meet::Blocked, false);
        s.group_move(false, &[(0, i)], ray(x + 50.0, 45.0), down, Meet::Blocked, false);
        s.stroke_end();
    }
    assert_eq!(at(&s)[..2], [(64.0, 64.0), (260.0, 45.0)]);
    // A stroke of walls: a terrain cell apart, as what covers nothing.
    s.place_step(true, Meet::Blocked, 1, "LTwl", 0, Random::default(), &Default::default(), ray(-900.0, -500.0), down);
    s.place_step(false, Meet::Blocked, 1, "LTwl", 0, Random::default(), &Default::default(), ray(-600.0, -500.0), down);
    s.stroke_end();
    assert_eq!(at(&s)[2..], [(-896.0, -512.0), (-768.0, -512.0), (-640.0, -512.0)]);
}

#[test]
fn doodads_not_on_each_other_and_placed_by_a_stroke() {
    let dir = TestDir::new("session-stroke");
    dir.write("wc3.bni", b"[map]\nroot=map\n");
    let mut t = w3e_rs::parse(&testdir::terrain()).unwrap();
    let plain = t.points[0].clone();
    (t.width, t.height, t.offset_x, t.offset_y) = (17, 17, -1024.0, -1024.0);
    t.points = vec![plain; 17 * 17];
    dir.write("map/war3map.w3e", &t.to_bytes().unwrap());
    dir.write("map/Doodads/Doodads.slk", &testdir::slk(&[&["doodID", "file", "numVar", "pathTex"], &["LTrc", "Doodads\\Rock", "1", "Four.tga"], &["LTfl", "Doodads\\Flower", "1", "_"]]));
    dir.write("map/Units/DestructableData.slk", &testdir::slk(&[&["DestructableID", "file", "numVar", "pathTex"], &["LTlt", "Doodads\\Tree", "1", "Four.tga"]]));
    dir.write("map/Four.tga", &testdir::tga(4, 4, |_, _| [255; 4]));
    let mut s = Session::open(dir.path()).unwrap();
    s.draw();
    let down = [0.0, 0.0, -1.0];
    let ray = |x: f32, y: f32| [(x + 1024.0) / 128.0, (y + 1024.0) / 128.0, 10.0];
    let said = |m: &[ServerMsg]| m.iter().rev().find_map(|m| if let ServerMsg::State(st) = m { Some(st.message.clone()) } else { None }).unwrap();
    let at = |s: &Session| s.placed.doodads.as_ref().map_or(Vec::new(), |d| d.doodads.iter().map(|d| (d.placement.x, d.placement.y)).collect::<Vec<_>>());
    let none = Random::default();
    // Held and moved far in one step: a tree at every free spot, the
    // cells of one touching the next's; one undo.
    s.place_step(true, Meet::Blocked, 1, "LTlt", 0, none, &Default::default(), ray(-500.0, 0.0), down);
    s.place_step(false, Meet::Blocked, 1, "LTlt", 0, none, &Default::default(), ray(-440.0, 0.0), down);
    assert_eq!(at(&s), [(-512.0, 0.0)], "no room yet");
    assert!(s.footprints_msg().is_none(), "not while it's held");
    s.place_step(false, Meet::Blocked, 1, "LTlt", 0, none, &Default::default(), ray(0.0, 0.0), down);
    assert_eq!(at(&s), [(-512.0, 0.0), (-384.0, 0.0), (-256.0, 0.0), (-128.0, 0.0), (0.0, 0.0)]);
    s.stroke_end();
    let numbers: Vec<i32> = s.placed.doodads.as_ref().unwrap().doodads.iter().map(|d| d.number).collect();
    assert_eq!(numbers, [0, 1, 2, 3, 4]);
    // What they cover, told once it's done.
    let Some(ServerMsg::Footprints { destructables, .. }) = s.footprints_msg() else { panic!() };
    assert_eq!(destructables.data.iter().filter(|c| **c & crate::pathing::DOODAD != 0).count(), 5 * 16);
    assert!(s.footprints_msg().is_none(), "nothing changed since");
    s.undo(false);
    assert_eq!(at(&s), []);
    s.undo(true);
    assert_eq!(at(&s).len(), 5);
    // A rock on a tree: no; with Shift held it may, but not right on it.
    assert!(said(&s.place_step(true, Meet::Blocked, 0, "LTrc", 0, none, &Default::default(), ray(64.0, 0.0), down)).contains("with Shift"));
    assert!(said(&s.place_step(true, Meet::Close, 0, "LTrc", 0, none, &Default::default(), ray(10.0, 0.0), down)).contains("right there"));
    let spot = s.place_spot(Meet::Blocked, 0, "LTrc", &Default::default(), ray(64.0, 0.0), down);
    assert_eq!((spot.x, spot.y, spot.width, spot.height, spot.cells.len()), (32, 30, 4, 4, 16));
    assert!(!spot.why.is_empty());
    assert_eq!(s.place_spot(Meet::Close, 0, "LTrc", &Default::default(), ray(64.0, 0.0), down).why, "");
    s.place_step(true, Meet::Close, 0, "LTrc", 0, none, &Default::default(), ray(64.0, 0.0), down);
    s.stroke_end();
    assert_eq!(at(&s)[5], (64.0, 0.0));
    // It stays there, on the trees: only moved is it asked, with those it
    // stands on; its height set and undone.
    s.group_move(true, &[(0, 5)], ray(64.0, 0.0), down, Meet::Blocked, false);
    assert!(said(&s.group_move(false, &[(0, 5)], ray(-64.0, 0.0), down, Meet::Blocked, false)).contains("in the way"));
    assert_eq!(at(&s)[5], (64.0, 0.0));
    s.group_move(false, &[(0, 5)], ray(-64.0, 0.0), down, Meet::Close, false);
    assert_eq!(at(&s)[5], (-64.0, 0.0));
    s.group_move(false, &[(0, 5)], ray(300.0, 0.0), down, Meet::Blocked, false);
    s.stroke_end();
    assert_eq!(at(&s)[5], (320.0, 0.0));
    // Pasted onto others: the same.
    s.copy(&[(0, 5)], None);
    assert!(said(&s.paste(ray(64.0, 0.0), down, Meet::Blocked, 0.0)).contains("in the way"));
    s.paste(ray(64.0, 0.0), down, Meet::Close, 0.0);
    assert_eq!(at(&s)[6], (64.0, 0.0));
    // The first refused, the stroke goes on to where there's room: its own undo.
    s.place_step(true, Meet::Blocked, 1, "LTlt", 0, none, &Default::default(), ray(0.0, 0.0), down);
    s.place_step(false, Meet::Blocked, 1, "LTlt", 0, none, &Default::default(), ray(0.0, 200.0), down);
    s.stroke_end();
    assert_eq!(at(&s)[7..], [(0.0, 128.0)]);
    s.undo(false);
    assert_eq!(at(&s).len(), 7);
    // Collisions off: over them all and on the grid still, but the stroke's
    // own not on each other; pasted and dragged the same.
    assert_eq!(s.place_spot(Meet::Ignored, 1, "LTlt", &Default::default(), ray(-250.0, 5.0), down).why, "");
    s.place_step(true, Meet::Ignored, 1, "LTlt", 0, none, &Default::default(), ray(-250.0, 5.0), down);
    s.place_step(false, Meet::Ignored, 1, "LTlt", 0, none, &Default::default(), ray(0.0, 5.0), down);
    s.stroke_end();
    assert_eq!(at(&s)[7..], [(-256.0, 0.0), (-128.0, 0.0), (0.0, 0.0)]);
    s.undo(false);
    assert_eq!(at(&s).len(), 7);
    s.copy(&[(0, 5)], None);
    s.paste(ray(0.0, 0.0), down, Meet::Ignored, 0.0);
    assert_eq!(at(&s)[7], (0.0, 0.0));
    s.undo(false);
    s.group_move(true, &[(0, 5)], ray(320.0, 0.0), down, Meet::Ignored, false);
    s.group_move(false, &[(0, 5)], ray(0.0, 0.0), down, Meet::Ignored, false);
    s.stroke_end();
    assert_eq!(at(&s)[5], (0.0, 0.0));
    s.undo(false);
    // Without a footprint: a cell apart from the stroke's own, on the ground.
    assert_eq!(s.place_spot(Meet::Blocked, 0, "LTfl", &Default::default(), ray(0.0, 500.0), down).width, 0);
    s.place_step(true, Meet::Blocked, 0, "LTfl", 0, none, &Default::default(), ray(-300.0, 500.0), down);
    s.place_step(false, Meet::Blocked, 0, "LTfl", 0, none, &Default::default(), ray(-44.0, 500.0), down);
    s.stroke_end();
    assert_eq!(at(&s)[7..], [(-300.0, 500.0), (-172.0, 500.0), (-44.0, 500.0)]);
}

#[test]
fn a_field_set_for_all_the_things_picked() {
    let dir = TestDir::new("session-several");
    dir.write("wc3.bni", b"[map]\nroot=map\n");
    dir.write("map/war3map.w3e", &testdir::terrain());
    dir.write("map/Doodads/Doodads.slk", &testdir::slk(&[&["doodID", "file", "numVar"], &["LTrc", "Doodads\\Rock", "1"]]));
    let mut s = Session::open(dir.path()).unwrap();
    s.draw();
    let down = [0.0, 0.0, -1.0];
    for x in [0.5, 1.5] {
        s.place_step(true, Meet::Blocked, 0, "LTrc", 0, Default::default(), &Default::default(), [x, 0.5, 10.0], down);
        s.stroke_end();
    }
    let n = s.placed.doodads.as_ref().unwrap().doodads.len() as u32;
    let both = [(0, n - 2), (0, n - 1)];
    let heights = |s: &Session| both.map(|(_, i)| s.placed.doodads.as_ref().unwrap().doodads[i as usize].placement.z);
    let before = heights(&s);
    s.thing_set(&both, "z", 300.0);
    assert_eq!(heights(&s), [300.0; 2]);
    s.undo(false);
    assert_eq!(heights(&s), before, "one undo");
}

#[test]
fn a_destructable_scaled_all_ways_alike() {
    let dir = TestDir::new("session-scale");
    dir.write("wc3.bni", b"[map]\nroot=map\n");
    dir.write("map/war3map.w3e", &testdir::terrain());
    dir.write("map/Doodads/Doodads.slk", &testdir::slk(&[&["doodID", "file", "numVar"], &["LTrc", "Doodads\\Rock", "1"]]));
    dir.write("map/Units/DestructableData.slk", &testdir::slk(&[&["DestructableID", "file", "numVar", "minScale", "maxScale"], &["LTlt", "Doodads\\Tree", "1", "2", "2"]]));
    let mut s = Session::open(dir.path()).unwrap();
    s.draw();
    let down = [0.0, 0.0, -1.0];
    s.place_step(true, Meet::Blocked, 0, "LTrc", 0, Random::default(), &Default::default(), [0.5, 0.5, 10.0], down);
    for scale in [Scale::Z, Scale::Xy] {
        s.place_step(true, Meet::Blocked, 1, "LTlt", 0, Random { rotation: false, scale }, &Default::default(), [1.5, 0.5, 10.0], down);
    }
    s.stroke_end();
    let scales = |s: &Session| s.placed.doodads.as_ref().unwrap().doodads.iter().map(|d| d.placement.scale).collect::<Vec<_>>();
    assert_eq!(scales(&s), [[1.0; 3], [1.0; 3], [2.0; 3]]);
    // Several of both kinds: each kind's own times; as it was, an uneven
    // one from elsewhere, till it's scaled.
    s.placed.doodads.as_mut().unwrap().doodads[1].placement.scale = [1.5, 1.0, 3.0];
    let all = [(0, 0), (0, 1), (0, 2)];
    s.group_shift(true, &all, [0.0; 3], 0.0, false, [1.0, 1.0, 4.0], 1.0);
    assert_eq!(scales(&s), [[1.0, 1.0, 4.0], [1.5, 1.0, 3.0], [2.0; 3]]);
    s.group_shift(false, &all, [0.0; 3], 0.0, false, [1.0, 1.0, 4.0], 2.0);
    assert_eq!(scales(&s), [[1.0, 1.0, 4.0], [3.0; 3], [4.0; 3]]);
    s.stroke_end();
    // Typed at the side: `scale` the destructables' alone.
    s.thing_set(&all, "scale", 0.5);
    assert_eq!(scales(&s), [[1.0, 1.0, 4.0], [0.5; 3], [0.5; 3]]);
}

#[test]
fn doodads_go_up_and_down_with_the_ground_under_them() {
    use crate::session::Random;
    let dir = TestDir::new("session-doodad-ground");
    dir.write("wc3.bni", b"[map]\nroot=map\n");
    dir.write("map/war3map.w3e", &testdir::terrain());
    dir.write("map/Doodads/Doodads.slk", &testdir::slk(&[&["doodID", "file", "numVar", "fixedRot", "minScale", "maxScale", "pathTex", "defScale", "canPlaceRandScale"], &["LTrc", "Doodads\\Rock", "1", "-1", "1", "1", "", "1", "0"]]));
    let mut s = Session::open(dir.path()).unwrap();
    s.draw();
    s.place_step(true, Meet::Blocked, 0, "LTrc", 0, Random::default(), &Default::default(), [1.0, 0.5, 10.0], [0.0, 0.0, -1.0]);
    s.stroke_end();
    let z = |s: &Session| s.placed.doodads.as_ref().unwrap().doodads[0].placement.z;
    let ground = |s: &Session| { let p = &s.placed.doodads.as_ref().unwrap().doodads[0].placement; s.ground_z(p.x, p.y).unwrap() };
    let was = z(&s);
    assert!((was - ground(&s)).abs() < 0.01);
    // Raised with the ground: on it still (the game puts it at its z).
    raise(&mut s, true);
    raise(&mut s, false);
    s.stroke_end();
    assert!(z(&s) > was + 100.0, "{} {was}", z(&s));
    assert!((z(&s) - ground(&s)).abs() < 0.01, "{} {}", z(&s), ground(&s));
    // One undo: the ground and the doodad as they were.
    s.undo(false);
    assert!((z(&s) - was).abs() < 0.01 && (ground(&s) - was).abs() < 0.01);
    s.undo(true);
    assert!((z(&s) - ground(&s)).abs() < 0.01);
    // A height given fixes it (the game keeps it then, else it puts the
    // doodad on the ground); the ground raised under it leaves it there.
    let flags = |s: &Session| s.placed.doodads.as_ref().unwrap().doodads[0].flags;
    assert_eq!(flags(&s), 2);
    s.thing_set(&[(0, 0)], "z", 0.0);
    assert_eq!(flags(&s), 6);
    raise(&mut s, true);
    s.stroke_end();
    assert_eq!(z(&s), 0.0);
}

/// What the page has by the messages told it: the terrain, where each cliff
/// model stands (by path, sorted), the things' instances.
#[derive(Default, Clone, PartialEq)]
struct Page {
    draw: Option<Draw>,
    cliffs: std::collections::BTreeMap<String, Vec<String>>,
    instances: Vec<Vec<f32>>,
    parts: usize,
}

impl Page {
    fn told(&mut self, msgs: Vec<ServerMsg>) {
        for m in msgs {
            match m {
                ServerMsg::Terrain(d) => self.draw = Some(d),
                ServerMsg::TerrainPart { x, y, part } => {
                    self.draw.as_mut().unwrap().put(x as usize, y as usize, &part);
                    self.parts += 1;
                }
                ServerMsg::Cliffs(c) => {
                    self.cliffs.clear();
                    self.cliffs_told(c, true);
                }
                ServerMsg::CliffsPart(c) => self.cliffs_told(c, false),
                ServerMsg::Instances(list) => self.instances = list,
                ServerMsg::InstancesPart(moved) => {
                    for m in moved {
                        let at = m.instance as usize * crate::placed::INSTANCE;
                        let i = &mut self.instances[m.model as usize][at..];
                        (i[2], i[16], i[17]) = (m.to[0], m.to[1], m.to[2]);
                    }
                }
                _ => {}
            }
        }
    }

    fn cliffs_told(&mut self, c: CliffsMsg, all: bool) {
        for m in c.meshes {
            // One it hasn't comes with its mesh.
            assert!(all || self.cliffs.contains_key(&m.path) || !m.positions.is_empty() || !m.error.is_empty(), "{}", m.path);
            let mut at: Vec<String> = m.instances.chunks(4).map(|i| format!("{i:?}")).collect();
            at.sort();
            self.cliffs.insert(m.path, at);
        }
    }

    /// Without the models nothing stands as.
    fn seen(mut self) -> Page {
        self.cliffs.retain(|_, at| !at.is_empty());
        self.parts = 0;
        self
    }
}

/// Every tool at random over the maps `STROKES` names (`:` between them),
/// with the game `WC3_GAME`: the page told piece by piece has what one told
/// all of it has. And how long a step takes each way.
#[test]
#[ignore = "needs WC3_GAME and STROKES, maps"]
fn strokes_shown_by_pieces_are_the_whole_on_real_maps() {
    use crate::edit::{Brush, Shape, Tool};
    let (game, maps) = (std::env::var("WC3_GAME").unwrap(), std::env::var("STROKES").unwrap());
    let steps: usize = std::env::var("STEPS").map_or(150, |v| v.parse().unwrap());
    for map in maps.split(':') {
        let dir = TestDir::new("strokes-pieces");
        dir.write("wc3.bni", format!("[project]\ngame=\"{game}\"\n\n[map]\nroot=\"{map}\"\n").as_bytes());
        let mut s = Session::open(dir.path()).unwrap();
        let mut page = Page::default();
        page.told(s.draw());
        let mut seed = 11u32;
        let mut roll = |n: u32| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 16) % n
        };
        let tools = [Tool::Raise, Tool::Lower, Tool::CliffUp, Tool::CliffDown, Tool::Ramp, Tool::Ramp, Tool::Texture, Tool::ShallowWater, Tool::Water, Tool::Smooth];
        let (mut pieces, mut whole) = (std::time::Duration::ZERO, std::time::Duration::ZERO);
        for step in 0..steps {
            let tool = tools[roll(tools.len() as u32) as usize];
            let ground = s.terrain.ground[roll(s.terrain.ground.len() as u32) as usize];
            let b = Brush { tool, size: 1.0 + roll(8) as f32, strength: 0.5, texture: (tool == Tool::Texture).then_some(ground), cliff: 0, flags: 0, variation: -1, pull: true, again: false, shape: Shape::Circle, mask: Vec::new() };
            let (x, y) = (roll(s.terrain.width) as f32, roll(s.terrain.height) as f32);
            for k in 0..3 {
                s.lay([x + k as f32, y, 100.0], [0.0, 0.0, -1.0], &b, k == 0);
            }
            let t = std::time::Instant::now();
            let had = page.parts;
            page.told(s.show());
            pieces += t.elapsed();
            if t.elapsed().as_millis() > 20 {
                eprintln!("  step {step}, {tool:?} {}: {:?}{}", b.size, t.elapsed(), if page.parts > had { "" } else { ", whole" });
            }
            s.edits.end();
            s.terrain_stroke = false;
            let t = std::time::Instant::now();
            let mut other = page.clone();
            let (shown, objects) = (s.shown.take(), s.objects.clone());
            other.told(s.terrain_msgs(false));
            other.told(s.place_objects());
            whole += t.elapsed();
            (s.shown, s.objects) = (shown, objects);
            let (a, b) = (page.clone().seen(), other.seen());
            assert!(a.draw == b.draw, "{map}: the terrain, step {step}, {tool:?}");
            assert!(a.cliffs == b.cliffs, "{map}: the cliffs, step {step}, {tool:?}");
            assert!(a.instances == b.instances, "{map}: the things, step {step}, {tool:?}");
        }
        eprintln!("{map}: {steps} steps, {} pieces; {:.1} ms a step, whole {:.1}", page.parts, pieces.as_secs_f64() * 1e3 / steps as f64, whole.as_secs_f64() * 1e3 / steps as f64);
        assert!(page.parts > steps / 2);
    }
}

/// A map's archive as the root: saved, changed, saved again: the archive
/// written over by the first save is still the root its files are of.
#[test]
fn a_map_root_saved_twice() {
    let dir = TestDir::new("session-map-twice");
    dir.write("wc3.bni", b"[map]\nroot=map.w3x\n");
    let filler: Vec<u8> = (0..200_000u32).flat_map(|n| n.wrapping_mul(2654435761).to_le_bytes()).collect();
    storm_rs::archive::MpqArchiveBuilder::new(dir.path().join("map.w3x")).add_file("filler.bin", filler).add_file("war3map.w3e", testdir::terrain()).build().unwrap();
    let mut s = Session::open(dir.path()).unwrap();
    s.draw();
    for n in 0..3 {
        raise(&mut s, true);
        s.stroke_end();
        // The pathing: in no root the first time, asked for.
        let saved = if n == 0 { s.save_into(dir.path().join("map.w3x")) } else { s.save() };
        assert!(matches!(saved.last(), Some(ServerMsg::State(st)) if !st.dirty && !st.message.contains("none of the map's roots")), "{n}: {:?}", saved.last());
    }
}

#[test]
fn a_tiles_pathing_wherever_it_lies_now_painted_later_and_opened_again() {
    let dir = TestDir::new("session-tile-rule");
    dir.write("wc3.bni", b"[map]\nroot=map\n");
    let mut t = w3e_rs::parse(&testdir::terrain()).unwrap();
    t.ground = vec![parser_rs::bin::Rawcode(*b"Ldrt"), parser_rs::bin::Rawcode(*b"Zblk")];
    dir.write("map/war3map.w3e", &t.to_bytes().unwrap());
    dir.write("map/TerrainArt/Terrain.slk", &testdir::slk(&[&["tileID", "dir", "file", "walkable", "flyable", "buildable"], &["Ldrt", "T", "Dirt", "1", "1", "1"], &["Zblk", "T", "Black", "0", "1", "0"]]));
    dir.write("map/war3map.wpm", &wpm_rs::Pathing { version: 0, width: 8, height: 4, cells: vec![wpm_rs::NO_WATER; 32] }.to_bytes().unwrap());
    let mut s = Session::open(dir.path()).unwrap();
    s.draw();
    let down = [0.0, 0.0, -1.0];
    let tile = |id: &[u8; 4], size: f32| crate::edit::Brush { tool: crate::edit::Tool::Texture, size, strength: 0.0, texture: Some(parser_rs::bin::Rawcode(*id)), cliff: -1, flags: 0, variation: 0, pull: true, again: false, shape: crate::edit::Shape::Square, mask: Vec::new() };
    let lay = |s: &mut Session, x: f32, brush: &crate::edit::Brush| {
        s.brush([x, 0.5, 9.0], down, brush, true);
        s.stroke_end();
    };
    let three = |s: &mut Session| s.pathing_now().data.iter().map(|c| c & crate::edit::PATHING_MASK).collect::<Vec<u8>>();
    let has = |s: &mut Session, f: u8| three(s).contains(&f);
    let (table, rule) = (wpm_rs::NO_WALK | wpm_rs::NO_BUILD, wpm_rs::NO_BUILD);
    // Black by its table; its pathing set: what lies there.
    lay(&mut s, 0.2, &tile(b"Zblk", 1.0));
    let now = three(&mut s);
    assert!(now.contains(&table) && !now.contains(&rule), "{now:?}");
    let msgs = s.tile_pathing(1, rule);
    assert!(msgs.iter().any(|m| matches!(m, ServerMsg::MapSettings(m) if m.tiles.iter().any(|t| t.id == "Zblk" && t.pathing == rule))), "{msgs:?}");
    assert!(has(&mut s, rule) && !has(&mut s, table));
    // Painted on: the same.
    lay(&mut s, 1.8, &tile(b"Zblk", 1.0));
    assert!(has(&mut s, rule) && !has(&mut s, table));
    // All of it dirt: nothing remembered; black again: by the rule.
    lay(&mut s, 1.0, &tile(b"Ldrt", 8.0));
    assert!(three(&mut s).iter().all(|f| *f == 0));
    lay(&mut s, 1.0, &tile(b"Zblk", 8.0));
    assert!(three(&mut s).iter().all(|f| *f == rule));
    // Building allowed by a pathing brush on what's just painted; undone.
    let off = crate::edit::Brush { tool: crate::edit::Tool::PathingOff, flags: wpm_rs::NO_BUILD, ..tile(b"Zblk", 1.0) };
    lay(&mut s, 1.0, &off);
    assert!(has(&mut s, 0) && has(&mut s, rule));
    s.undo(false);
    assert!(three(&mut s).iter().all(|f| *f == rule));
    // Saved, opened again: the rule still, the file by it.
    save(&mut s);
    assert_eq!(std::fs::read_to_string(dir.path().join("tiles.bni")).unwrap(), wc3_server::tile_pathing::write(&[("Zblk".to_string(), rule)].into()));
    assert!(wpm_rs::parse(&std::fs::read(dir.path().join("map/war3map.wpm")).unwrap()).unwrap().cells.iter().all(|c| c & crate::edit::PATHING_MASK == rule));
    let mut s = Session::open(dir.path()).unwrap();
    s.draw();
    lay(&mut s, 1.0, &tile(b"Ldrt", 8.0));
    lay(&mut s, 1.0, &tile(b"Zblk", 8.0));
    assert!(three(&mut s).iter().all(|f| *f == rule));
    // Changed on disk while it's open: taken in, a step to undo.
    dir.write("tiles.bni", b"[forbids]\nZblk=1,0,0\n");
    let msgs = s.disk_changed(&[dir.path().join("tiles.bni")]);
    assert!(msgs.iter().any(|m| matches!(m, ServerMsg::MapSettings(_))), "{msgs:?}");
    assert!(three(&mut s).iter().all(|f| *f == wpm_rs::NO_WALK));
    s.undo(false);
    assert!(three(&mut s).iter().all(|f| *f == rule));
    // The table's own again, by a command: no rule kept; undone, redone.
    let (answers, _) = crate::commands::run(&mut s, &serde_json::json!({"do": "tile_pathing", "tile": "Zblk", "forbids": ["walking", "building"]}));
    assert!(answers[0]["ok"].is_string(), "{answers}");
    assert!(three(&mut s).iter().all(|f| *f == table));
    s.undo(false);
    assert!(three(&mut s).iter().all(|f| *f == rule));
    s.undo(true);
    save(&mut s);
    assert!(!dir.path().join("tiles.bni").exists());
}

/// Object data kept on disk as its text (`war3map.w3u.bni`): read as the
/// binary, saved with only the lines that change, open in VS Code as the
/// author wrote it; one that doesn't read leaves the editor's.
#[test]
fn objects_kept_as_their_text() {
    use w3abdhqtu_rs::{Kind, Value};
    let dir = TestDir::new("session-text-form");
    dir.write("wc3.bni", b"[map]\nroot=map\n");
    dir.write("map/war3map.w3e", &testdir::terrain());
    dir.write("map/war3map.w3i", &testdir::info());
    dir.write("map/Units/UnitMetaData.slk", &testdir::slk(&[&["ID", "field", "type", "displayName"], &["uhpm", "HP", "int", "HP"], &["unam", "Name", "string", "Name"]]));
    let text = "// my units\n[w3u]\nversion=2\n\n// the hero\n[h000] // Alice\n_parent=hfoo\nHP=500 // was 400\nName=\"Alice\"\n";
    dir.write("map/war3map.w3u.bni", text.as_bytes());
    let file = dir.path().join("map/war3map.w3u.bni");
    let mut s = Session::open(dir.path()).unwrap();
    s.draw();
    let hp = |s: &Session| s.placed.objects[&Kind::Unit].customs[0].mods().next().unwrap().value.clone();
    assert_eq!(hp(&s), Value::Int(500));
    let path = s.follow().into_iter().find(|(n, _)| n == "war3map.w3u").unwrap().1;
    assert!(path.ends_with("war3map.w3u.bni"), "{path}");
    // Edited and saved: its line, the comments as they were, no binary made.
    let set = |s: &mut Session, hp: i32| {
        s.placed.objects.get_mut(&Kind::Unit).unwrap().customs[0].sets[0].mods[0].value = Value::Int(hp);
        s.edits.dirty.objects |= crate::objdata::bit(Kind::Unit);
    };
    set(&mut s, 650);
    save(&mut s);
    let saved = text.replace("HP=500", "HP=650");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), saved);
    assert!(!dir.path().join("map/war3map.w3u").exists());
    // Its own save isn't a change.
    assert!(s.disk_changed(&[file.clone()]).is_empty());
    // Open in VS Code: the author's text is the editor's, a change goes into it.
    assert!(s.text_changed(&path, &saved).is_empty());
    set(&mut s, 700);
    let out = s.sync_docs();
    assert!(matches!(&out[..], [ServerMsg::TextOut { text, .. }] if *text == saved.replace("HP=650", "HP=700")), "{out:?}");
    assert_eq!(s.edits.dirty.objects, 0);
    s.text_changed(&path, &saved.replace("HP=650", "HP=800"));
    assert_eq!(hp(&s), Value::Int(800));
    s.text_closed(&path);
    // A merge's marks in it: the editor's stay, said; mended, read.
    s.edits.dirty = Default::default();
    std::fs::write(&file, saved.replace("HP=650", "<<<<<<< HEAD\nHP=")).unwrap();
    let msgs = s.disk_changed(&[file.clone()]);
    assert!(matches!(&msgs[..], [ServerMsg::State(m)] if m.message.contains("war3map.w3u.bni:")), "{msgs:?}");
    assert_eq!(hp(&s), Value::Int(800));
    std::fs::write(&file, saved.replace("HP=650", "HP=900")).unwrap();
    s.disk_changed(&[file]);
    assert_eq!(hp(&s), Value::Int(900));
}

/// The map's info and regions kept on disk as their text: edited, saved,
/// typed in VS Code and broken, as object data's is.
#[test]
fn info_and_regions_kept_as_their_text() {
    let dir = TestDir::new("session-small-forms");
    dir.write("wc3.bni", b"[map]\nroot=map\n");
    dir.write("map/war3map.w3e", &testdir::terrain());
    let info = w3i_rs::text::to_text(&w3i_rs::parse(&testdir::info()).unwrap());
    let info = info.replacen("[w3i]\n", "// my map\n[w3i]\n", 1);
    dir.write("map/war3map.w3i.bni", info.as_bytes());
    let text = "[w3r]\nversion=5\n\n// the gate\n[Gate]\nindex=0\nleft=-64 // west\nright=64\ntop=64\n";
    dir.write("map/war3map.w3r.bni", text.as_bytes());
    let (kept, file) = (dir.path().join("map/war3map.w3i.bni"), dir.path().join("map/war3map.w3r.bni"));
    let mut s = Session::open(dir.path()).unwrap();
    s.draw();
    assert_eq!(s.placed.regions.as_ref().unwrap().regions[0].left, -64.0);
    s.placed.regions.as_mut().unwrap().regions[0].left = -128.0;
    s.edits.dirty.regions = true;
    s.info.as_mut().unwrap().author = "Me".into();
    s.edits.dirty.info = true;
    save(&mut s);
    let saved = text.replace("-64", "-128");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), saved);
    let now = std::fs::read_to_string(&kept).unwrap();
    assert!(now.starts_with("// my map\n[w3i]\n") && now.contains("author=\"Me\""), "{now}");
    let changed = now.lines().zip(info.lines()).filter(|(a, b)| a != b).count();
    assert!(changed <= 1 && now.lines().count() == info.lines().count(), "{now}");
    assert!(!dir.path().join("map/war3map.w3r").exists() && !dir.path().join("map/war3map.w3i").exists());
    assert!(s.disk_changed(&[file.clone(), kept]).is_empty());
    let path = s.follow().into_iter().find(|(n, _)| n == "war3map.w3r").unwrap().1;
    s.text_changed(&path, &saved.replace("-128", "-256"));
    assert_eq!(s.placed.regions.as_ref().unwrap().regions[0].left, -256.0);
    s.text_closed(&path);
    s.edits.dirty = Default::default();
    std::fs::write(&file, saved.replace("left=", "<<<<<<< HEAD\nleft=")).unwrap();
    let msgs = s.disk_changed(&[file]);
    assert!(matches!(&msgs[..], [ServerMsg::State(m)] if m.message.contains("war3map.w3r.bni:")), "{msgs:?}");
    assert_eq!(s.placed.regions.as_ref().unwrap().regions[0].left, -256.0);
}

/// What's placed kept on disk as its text: a drag's steps don't write it,
/// its end does, only the lines that change.
#[test]
fn doodads_kept_as_their_text() {
    let dir = TestDir::new("session-doo-text");
    dir.write("wc3.bni", b"[map]\nroot=map\n");
    dir.write("map/war3map.w3e", &testdir::terrain());
    dir.write("map/Doodads/Doodads.slk", &testdir::slk(&[&["doodID", "file", "numVar"], &["LTrc", "Doodads\\Rock", "1"]]));
    let text = "[doodads]\nversion=8\nsubversion=11\n\n// a rock\n[doodad]\nid=LTrc\nx=0 // west\ny=0\nnumber=7\n\n// another\n[doodad]\nid=LTrc\nx=-64\ny=0\nnumber=8\n";
    dir.write("map/war3map.doo.bni", text.as_bytes());
    let mut s = Session::open(dir.path()).unwrap();
    s.draw();
    let file = dir.path().join("map/war3map.doo.bni");
    let path = s.follow().into_iter().find(|(n, _)| n == "war3map.doo").unwrap().1;
    s.text_changed(&path, text);
    assert!(s.sync_docs().is_empty());
    let down = [0.0, 0.0, -1.0];
    s.move_thing(0, 0, [1.5, 0.5, 10.0], down, true);
    assert!(s.sync_docs().is_empty(), "in a drag");
    s.move_thing(0, 0, [2.0, 0.5, 10.0], down, false);
    s.stroke_end();
    let out = s.sync_docs();
    let [ServerMsg::TextOut { text: moved, .. }] = &out[..] else { panic!("{out:?}") };
    assert!(moved.contains("// a rock\n[doodad]\nid=LTrc\nx=128 // west\ny=0\n") && moved.ends_with(&text[text.find("\n// another").unwrap()..]), "{moved}");
    assert!(s.sync_docs().is_empty() && !s.edits.dirty.doodads);
    // One that doesn't read is left alone, the editor's own not lost.
    s.text_changed(&path, "<<<<<<<");
    s.delete(0, 0);
    assert!(s.sync_docs().is_empty() && s.edits.dirty.doodads);
    // Closed, with nothing kept: written into the file on disk.
    s.text_closed(&path);
    save(&mut s);
    let now = std::fs::read_to_string(&file).unwrap();
    assert!(!now.contains("a rock") && now.ends_with(&text[text.find("\n// another").unwrap()..]), "{now}");
    assert!(!dir.path().join("map/war3map.doo").exists());
}

/// The terrain kept as its text and points: brushes write the points, the
/// text's lists are taken in by their codes.
#[test]
fn a_terrain_kept_as_its_text() {
    let dir = TestDir::new("session-w3e-text");
    dir.write("wc3.bni", b"[map]\nroot=map\n");
    let t = w3e_rs::parse(&testdir::terrain()).unwrap();
    let text = format!("// mine\n{}", w3e_rs::text::to_text(&t));
    dir.write("map/war3map.w3e.bni", text.as_bytes());
    let (file, half) = (dir.path().join("map/war3map.w3e.bni"), dir.path().join("map/war3map.w3e.bin"));
    // Without its points: said, not "no terrain".
    let e = Session::open(dir.path()).err().unwrap();
    assert!(e.contains("war3map.w3e.bin"), "{e}");
    dir.write("map/war3map.w3e.bin", &w3e_rs::points::to_bytes(&t).unwrap());
    let mut s = Session::open(dir.path()).unwrap();
    s.draw();
    assert_eq!(s.terrain, t);
    s.terrain.points[1].height += 7;
    s.edits.dirty.terrain = true;
    save(&mut s);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), text);
    let kept = w3e_rs::points::parse(&std::fs::read(&half).unwrap()).unwrap();
    assert_eq!(kept.points, s.terrain.points);
    assert!(!dir.path().join("map/war3map.w3e").exists() && s.disk_changed(&[file.clone(), half.clone()]).is_empty());
    // Open in VS Code, a point changed and not saved: the text's own is no
    // change; its list moved is, by the codes.
    let path = s.follow().into_iter().find(|(n, _)| n == "war3map.w3e").unwrap().1;
    s.terrain.points[1].height += 7;
    assert!(s.text_changed(&path, &text).is_empty());
    let v = s.terrain.flags_version();
    let codes = |s: &Session| s.terrain.points.iter().map(|p| s.terrain.ground[p.texture(v) as usize]).collect::<Vec<_>>();
    let (before, height) = (codes(&s), s.terrain.points[1].height);
    let ground = text.lines().find(|l| l.starts_with("ground=")).unwrap();
    let moved = text.replace(ground, &format!("ground=Xnew,{}", &ground["ground=".len()..]));
    s.text_changed(&path, &moved);
    assert!(s.terrain.ground[0].to_string() == "Xnew" && codes(&s) == before && s.terrain.points[1].height == height);
    assert!(s.sync_docs().is_empty());
    // Its document saves the text; the editor the points.
    s.edits.dirty.terrain = true;
    save(&mut s);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), text);
    assert_eq!(w3e_rs::points::parse(&std::fs::read(&half).unwrap()).unwrap().ground, s.terrain.ground);
    // Read from disk by a brush's change made elsewhere: the points alone.
    s.text_closed(&path);
    std::fs::write(&file, &moved).unwrap();
    s.disk_changed(&[file.clone()]);
    let mut other = s.terrain.clone();
    other.points[0].height += 1;
    std::fs::write(&half, w3e_rs::points::to_bytes(&other).unwrap()).unwrap();
    s.edits.dirty = Default::default();
    s.disk_changed(&[half]);
    assert_eq!(s.terrain, other);
}

/// The pathing kept as its text: what's painted alone, which stays its own
/// whatever stands there, and made with the rest when it's read.
#[test]
fn a_pathing_kept_as_its_text() {
    let dir = TestDir::new("session-wpm-text");
    dir.write("wc3.bni", b"[map]\nroot=map\n");
    dir.write("map/war3map.w3e", &testdir::terrain());
    // (The tables: Ldrt the terrain's ground, free.)
    dir.write("map/TerrainArt/Terrain.slk", b"ID;PWXL;N;E\nB;X4;Y2;D0\nC;X1;Y1;K\"tileID\"\nC;X2;K\"walkable\"\nC;X3;K\"flyable\"\nC;X4;K\"buildable\"\nC;X1;Y2;K\"Ldrt\"\nC;X2;K1\nC;X3;K1\nC;X4;K1\nE\n");
    let text = "// a wall\n[wpm]\nwidth=8\nheight=4\n\n[set no walking] // here\n1-2=3 // two cells\n";
    dir.write("map/war3map.wpm.bni", text.as_bytes());
    let (file, binary) = (dir.path().join("map/war3map.wpm.bni"), dir.path().join("map/war3map.wpm"));
    let on_disk = || std::fs::read_to_string(&file).unwrap();
    let mut s = Session::open(dir.path()).unwrap();
    s.draw();
    let cell = |s: &Session, x, y| s.placed.pathing.as_ref().unwrap().cell(x, y).unwrap();
    assert_eq!((cell(&s, 3, 1), cell(&s, 3, 0)), (wpm_rs::NO_WATER | wpm_rs::NO_WALK, wpm_rs::NO_WATER));
    // The file's the build's: the same made of the text.
    let read = |s: &Session| wpm_rs::parse(&s.game.read("war3map.wpm").unwrap().0).unwrap();
    assert_eq!(&read(&s), s.placed.pathing.as_ref().unwrap());
    // The terrain changed and saved: the text is as it was.
    let down = [0.0, 0.0, -1.0];
    let brush = |tool, flags, size| crate::edit::Brush { tool, size, strength: 0.1, texture: None, cliff: -1, flags, variation: -1, pull: true, again: false, shape: crate::edit::Shape::Square, mask: Vec::new() };
    s.brush([1.0, 0.5, 9.0], down, &brush(crate::edit::Tool::Raise, 0, 2.0), true);
    s.stroke_end();
    save(&mut s);
    assert!(on_disk() == text && !binary.exists());
    // A tile that forbids walking laid everywhere, and taken off: the wall
    // is still there.
    for forbids in [wpm_rs::NO_WALK, 0] {
        std::fs::write(dir.path().join("tiles.bni"), format!("[forbids]\nLdrt={},0,0\n", (forbids != 0) as u8)).unwrap();
        s.disk_changed(&[dir.path().join("tiles.bni")]);
        s.edits.dirty.pathing = true;
        save(&mut s);
        assert_eq!(on_disk(), text, "{forbids}");
    }
    assert_eq!((cell(&s, 3, 1) & wpm_rs::NO_WALK, cell(&s, 3, 0) & wpm_rs::NO_WALK), (wpm_rs::NO_WALK, 0));
    // A stroke: its cells' lines alone.
    s.brush([1.6, 0.1, 9.0], down, &brush(crate::edit::Tool::PathingOn, wpm_rs::NO_BUILD, 0.25), true);
    s.stroke_end();
    save(&mut s);
    assert!(on_disk().starts_with(text.trim_end()) && on_disk().contains("[set no building]\n0=6\n"), "{}", on_disk());
    assert_eq!(&read(&s), s.placed.pathing.as_ref().unwrap());
    // Its text open in VS Code: taken in, an undo; a stroke goes to it.
    let path = s.follow().into_iter().find(|(n, _)| n == "war3map.wpm").unwrap().1;
    let now = on_disk();
    assert!(s.text_changed(&path, &now).is_empty() && s.sync_docs().is_empty());
    s.text_changed(&path, &now.replace("1-2=3", "1-2=3,5"));
    assert_eq!(cell(&s, 5, 2), wpm_rs::NO_WATER | wpm_rs::NO_WALK);
    s.undo(false);
    assert_eq!(cell(&s, 5, 2), wpm_rs::NO_WATER);
    assert!(matches!(&s.sync_docs()[..], [ServerMsg::TextOut { text, .. }] if *text == now));
    assert!(!s.text_changed(&path, &now.replace("height=4", "height=8")).is_empty() && cell(&s, 3, 1) & wpm_rs::NO_WALK != 0);
    s.text_changed(&path, &now);
    s.text_closed(&path);
    // Changed on disk; then one that isn't this terrain's: said, and never
    // written over.
    std::fs::write(&file, now.replace("1-2=3", "1-2=4")).unwrap();
    s.edits.dirty = Default::default();
    s.disk_changed(&[file.clone()]);
    assert_eq!((cell(&s, 4, 1) & wpm_rs::NO_WALK, cell(&s, 3, 1) & wpm_rs::NO_WALK), (wpm_rs::NO_WALK, 0));
    let other = now.replace("width=8", "width=12");
    std::fs::write(&file, &other).unwrap();
    let mut s = Session::open(dir.path()).unwrap();
    s.draw();
    assert!(s.notes.iter().any(|n| n.contains("painted on 12 by 4")), "{:?}", s.notes);
    s.edits.dirty.pathing = true;
    let said = format!("{:?}", s.save());
    assert!(said.contains("mend it first") && on_disk() == other, "{said}");
}

#[test]
fn doodads_placed_by_the_palettes_brush() {
    use crate::edit::Shape;
    use crate::spread::Spread;
    let dir = TestDir::new("session-spread");
    dir.write("wc3.bni", b"[map]\nroot=map\n");
    let mut t = w3e_rs::parse(&testdir::terrain()).unwrap();
    let plain = t.points[0].clone();
    (t.width, t.height, t.offset_x, t.offset_y) = (17, 17, -1024.0, -1024.0);
    t.points = vec![plain; 17 * 17];
    dir.write("map/war3map.w3e", &t.to_bytes().unwrap());
    dir.write(
        "map/Doodads/Doodads.slk",
        &testdir::slk(&[&["doodID", "file", "numVar", "pathTex"], &["LTfl", "Doodads\\Flower", "5", "_"], &["LTno", "Doodads\\Nothing", "1", "_"]]),
    );
    dir.write("map/Units/DestructableData.slk", &testdir::slk(&[&["DestructableID", "file", "numVar", "pathTex"], &["LTlt", "Doodads\\Tree", "1", "Four.tga"]]));
    dir.write("map/Four.tga", &testdir::tga(4, 4, |_, _| [255; 4]));
    // A flower 40 by 30 by its extent: 40 apart.
    let extent = mdx_rs::Extent { radius: 30.0, min: [-20.0, -15.0, 0.0], max: [20.0, 15.0, 10.0] };
    let info = mdx_rs::Info { name: mdx_rs::Fixed::new("Flower", 80), animation_file: mdx_rs::Fixed::new("", 260), extent, blend_time: 150 };
    let flower = mdx_rs::Model { chunks: vec![mdx_rs::Chunk::Version(800), mdx_rs::Chunk::Info(info)] };
    dir.write("map/Doodads/Flower.mdx", &flower.to_bytes().unwrap());
    let mut s = Session::open(dir.path()).unwrap();
    s.draw();
    let down = [0.0, 0.0, -1.0];
    let ray = |x: f32, y: f32| [(x + 1024.0) / 128.0, (y + 1024.0) / 128.0, 10.0];
    let at = |s: &Session| s.placed.doodads.as_ref().map_or(Vec::new(), |d| d.doodads.iter().map(|d| (d.placement.x, d.placement.y)).collect::<Vec<_>>());
    let of = |size, shape| Spread { size, shape, mask: Vec::new(), variation: None };
    let (three, circle) = (&of(2, Shape::Square), &of(2, Shape::Circle));
    // Trees by the square of 3 by 3, their textures' side apart, one undo.
    s.place_step(true, Meet::Blocked, 1, "LTlt", 0, Random::default(), three, ray(0.0, 0.0), down);
    s.stroke_end();
    let mut trees = at(&s);
    trees.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let side = [-128.0, 0.0, 128.0];
    assert_eq!(trees, side.iter().flat_map(|x| side.map(|y| (*x, y))).collect::<Vec<_>>());
    // What the next would cover: a column of it has room.
    let spot = s.place_spot(Meet::Blocked, 1, "LTlt", three, ray(256.0, 0.0), down);
    assert_eq!((spot.width, spot.height, spot.why.as_str()), (12, 12, ""));
    assert_eq!([1, 2].map(|v| spot.cells.iter().filter(|c| **c == v).count()), [6 * 16, 3 * 16]);
    let full = s.place_spot(Meet::Blocked, 1, "LTlt", three, ray(0.0, 0.0), down);
    assert!(!full.why.is_empty() && full.cells.iter().all(|c| *c == 1));
    // Only those with room are put.
    s.place_step(true, Meet::Blocked, 1, "LTlt", 0, Random::default(), three, ray(256.0, 0.0), down);
    s.stroke_end();
    assert_eq!(at(&s).len(), 9 + 6);
    s.undo(false);
    s.undo(false);
    assert!(at(&s).is_empty());
    // Flowers by the circle: 7, their models' longer side apart; held where
    // it is, none more; led on, not on each other. Variations by chance.
    s.place_step(true, Meet::Blocked, 0, "LTfl", 0, Random::default(), circle, ray(0.0, 0.0), down);
    assert_eq!(at(&s).len(), 7);
    assert!(at(&s).contains(&(40.0, 0.0)) && at(&s).contains(&(-20.0, 40.0)), "{:?}", at(&s));
    s.place_step(false, Meet::Blocked, 0, "LTfl", 0, Random::default(), circle, ray(0.0, 0.0), down);
    assert_eq!(at(&s).len(), 7);
    s.place_step(false, Meet::Blocked, 0, "LTfl", 0, Random::default(), circle, ray(400.0, 0.0), down);
    s.stroke_end();
    let all = at(&s);
    assert!(all.len() > 20, "{}", all.len());
    for (i, a) in all.iter().enumerate() {
        assert!(all[..i].iter().all(|b| (a.0 - b.0).hypot(a.1 - b.1) > 39.0));
    }
    let d = &s.placed.doodads.as_ref().unwrap().doodads;
    assert!(d.iter().any(|x| x.placement.variation != d[0].placement.variation) && d.iter().all(|x| x.placement.variation < 5));
    s.undo(false);
    assert!(at(&s).is_empty());
    // At the map's corner: those inside it.
    s.place_step(true, Meet::Blocked, 0, "LTfl", 0, Random::default(), &of(8, Shape::Square), ray(-1024.0, -1024.0), down);
    s.stroke_end();
    assert_eq!(at(&s).len(), 64);
    s.undo(false);
    // Without a size of its own, and a unit: one.
    s.place_step(true, Meet::Blocked, 0, "LTno", 0, Random::default(), three, ray(0.0, 0.0), down);
    s.stroke_end();
    assert_eq!(at(&s).len(), 1);
    s.place_step(true, Meet::Blocked, 2, "hfoo", 0, Random::default(), three, ray(300.0, 300.0), down);
    s.stroke_end();
    assert_eq!(s.placed.units.as_ref().unwrap().units.len(), 1);
    // The ghosts: one where each is put.
    let spots = |m: Vec<ServerMsg>| m.into_iter().find_map(|m| if let ServerMsg::Ghost { spots, .. } = m { Some(spots) } else { None }).unwrap();
    assert_eq!(spots(s.ghost(0, "LTfl", 0, circle)).len(), 7 * 2);
    assert_eq!(spots(s.ghost(0, "LTfl", 0, &Spread::default())), [0.0, 0.0]);
    assert!(s.ghost(0, "LTfl", 0, circle).iter().any(|m| matches!(m, ServerMsg::Ghost { variations: 5, .. })));
    // All of the variation asked for.
    s.undo(false);
    s.undo(false);
    s.place_step(true, Meet::Blocked, 0, "LTfl", 0, Random::default(), &Spread { variation: Some(3), ..circle.clone() }, ray(0.0, 0.0), down);
    s.stroke_end();
    let d = &s.placed.doodads.as_ref().unwrap().doodads;
    assert!(d.len() == 7 && d.iter().all(|x| x.placement.variation == 3));
}
