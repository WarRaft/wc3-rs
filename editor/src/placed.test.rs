use super::*;
use crate::testdir::{self, TestDir};
use mdx_rs::{Chunk, Extent, Fixed, Material, Model as Mdx, Sequence};

#[test]
fn model_paths_as_the_game_reads_them() {
    assert_eq!(model_path("units\\human\\Footman\\Footman"), "units\\human\\Footman\\Footman.mdx");
    assert_eq!(model_path("Objects\\Chest\\chest.mdl"), "Objects\\Chest\\chest.mdx");
    assert_eq!(model_path("a.b\\c.mdx"), "a.b\\c.mdx");
    assert_eq!(strip_extension("Doodads\\x.y\\Tree.mdl"), "Doodads\\x.y\\Tree");
}

/// A box model 128 across, its one texture team colour (replaceable 1),
/// or a file.
fn cube(texture: mdx_rs::Texture) -> Vec<u8> {
    let g = mdx_rs::Geoset {
        vertices: vec![[-64.0, -64.0, 0.0], [64.0, 64.0, 128.0], [64.0, -64.0, 0.0]],
        normals: vec![[0.0, 0.0, 1.0]; 3],
        face_types: vec![4],
        face_groups: vec![3],
        faces: vec![0, 1, 2],
        vertex_groups: vec![0; 3],
        matrix_groups: vec![1],
        matrix_indices: vec![0],
        uv_sets: vec![vec![[0.0; 2]; 3]],
        ..Default::default()
    };
    let layer = mdx_rs::Layer { filter_mode: 1, shading: 0x10, texture_id: 0, texture_animation_id: u32::MAX, coord_id: 0, alpha: 1.0, rest: vec![] };
    let stand = Sequence { name: Fixed::new("Stand", 80), start: 0, end: 100, move_speed: 0.0, flags: 0, rarity: 0.0, sync_point: 0, extent: Extent::default() };
    Mdx {
        chunks: vec![
            Chunk::Version(800),
            Chunk::Sequences(vec![stand]),
            Chunk::Textures(vec![texture]),
            Chunk::Materials(vec![Material { priority_plane: 0, flags: 0, shader: None, layers: vec![layer] }]),
            Chunk::Geosets(vec![g]),
        ],
    }
    .to_bytes()
    .unwrap()
}

#[test]
fn doodads_and_units_with_their_models_and_what_a_ray_meets() {
    let dir = TestDir::new("placed");
    dir.write("Doodads/Doodads.slk", &testdir::slk(&[&["doodID", "dir", "file", "numVar", "vertR02"], &["LTrc", "Doodads", "Rock", "2", "128"]]));
    dir.write("Units/UnitUI.slk", &testdir::slk(&[&["unitUIID", "file", "modelScale"], &["hfoo", "Units\\Footman", "2"]]));
    // The doodad's second variation: its name and the number.
    dir.write("Doodads/Rock/Rock1.mdx", &cube(mdx_rs::Texture { replaceable_id: 0, path: Fixed::new("Textures\\Rock.blp", 260), flags: 0 }));
    dir.write("Textures/Rock.blp", &testdir::tga(2, 2, |_, _| [9, 9, 9, 255]));
    dir.write("Units/Footman.mdx", &cube(mdx_rs::Texture { replaceable_id: 1, path: Fixed::new("", 260), flags: 0 }));
    dir.write("ReplaceableTextures/TeamColor/TeamColor01.blp", &testdir::tga(2, 2, |_, _| [0, 0, 255, 255]));
    let doodad = |id: &[u8; 4], x: f32, y: f32| doo_rs::Doodad {
        placement: doo_rs::Placement::new(Rawcode(*id), x, y),
        flags: 2,
        life: 100,
        item_table: -1,
        item_sets: vec![],
        number: 0,
        reforged: Default::default(),
    };
    let mut rock = doodad(b"LTrc", 256.0, 128.0);
    rock.placement.variation = 1;
    // Its height fixed: without the flag the game puts it on the ground.
    rock.placement.z = 64.0;
    rock.flags = 2 | crate::placed::FIXED_Z;
    let doo = doo_rs::Doodads {
        version: 8,
        subversion: 11,
        layout: doo_rs::Layout::Classic,
        doodads: vec![rock, doodad(b"XXXX", 0.0, 0.0)],
        special_version: 0,
        specials: vec![],
    };
    dir.write("war3map.doo", &doo.to_bytes().unwrap());
    let mut units = doo_rs::Units { version: 8, subversion: 11, layout: doo_rs::Layout::Classic, units: vec![] };
    units.units.push(doo_rs::Unit::new(Rawcode(*b"hfoo"), 128.0, 128.0, 1));
    dir.write("war3mapUnits.doo", &units.to_bytes().unwrap());

    let game = wc3_server::game::Lookup { game: vec![], roots: vec![dir.path().to_path_buf()], ..Default::default() }.open().0;
    let types = Types::load(&game);
    let t = w3e_rs::parse(&testdir::terrain()).unwrap();
    let draw = Draw { offset: [0.0, 0.0], ..crate::terrain::Draw::new(&t, &crate::terrain::Grounds { ids: vec![], blight: 0, cliff_ground: vec![] }, crate::terrain::tile_flags(&t), &|_| false, 0.0) };
    let o = Objects::load(&game, &types, &draw);
    assert_eq!(o.notes, ["Not drawn, types the game's tables and the map's object data don't have: XXXX"]);
    assert_eq!(o.models.iter().map(|m| m.path.as_str()).collect::<Vec<_>>(), ["Doodads\\Rock\\Rock1.mdx", "Units\\Footman.mdx"]);
    // The rock: at (2, 1) cells, 0.5 up (its z), tinted by its
    // variation's vertR (its number one more than the variation); its texture decoded.
    let rock = &o.models[0].instances;
    assert_eq!(&rock[..4], [2.0, 1.0, 0.5, 0.0]);
    assert_eq!(rock[7], 128.0 / 255.0);
    assert_eq!(o.models[0].geosets[0].layers[0].texture, 0);
    assert_eq!(o.textures[0].rgba[..4], [9, 9, 9, 255]);
    // The footman: on the ground (0), twice its size, Player 2's colour.
    let foot = &o.models[1].instances;
    assert_eq!(&foot[..3], [1.0, 1.0, 0.0]);
    assert_eq!(foot[4], 2.0 / 128.0);
    assert_eq!(&foot[10..13], [0.0, 0.0, 1.0]);
    assert_eq!(o.models[1].geosets[0].layers[0].texture, texture::TEAM_COLOR);
    // A ray down onto the footman meets it; one beside both, nothing.
    let hit = o.pick([1.0, 1.0, 10.0], [0.0, 0.0, -1.0]).unwrap();
    assert_eq!((hit.kind, hit.player, hit.index), (Kind::Unit, Some(1), 0));
    assert!(o.pick([5.0, 5.0, 10.0], [0.0, 0.0, -1.0]).is_none());
    // Along the ground: the footman's triangle.
    assert_eq!(o.pick([1.2, -5.0, 0.6], [0.0, 1.0, 0.0]).unwrap().kind, Kind::Unit);
}

#[test]
fn a_start_locations_model_world_edit_art_says() {
    let dir = crate::testdir::TestDir::new("placed-sloc");
    dir.write("wc3.bni", b"[map]\nroot=map\n");
    dir.write("map/war3map.w3e", &crate::testdir::terrain());
    dir.write("map/UI/WorldEditData.txt", b"[WorldEditArt]\nStartLocation=Objects\\StartLocation\\StartLocation.mdl\n");
    let s = crate::session::Session::open(dir.path()).unwrap();
    // The .mdl as the game reads it.
    assert_eq!(world_edit_art(&s.game, "StartLocation").as_deref(), Some("Objects\\StartLocation\\StartLocation.mdx"));
    assert_eq!(world_edit_art(&s.game, "Nothing"), None);
}

/// A model that isn't anywhere (a dummy unit's `1.mdx`, a map's trick to
/// have nothing drawn): said. A text model (`.mdl`, as Reforged maps
/// import them) of the name read as the game does; a broken one's error at
/// its line.
#[test]
fn a_dummys_missing_model_said_and_text_models_read() {
    let dir = TestDir::new("placed-missing");
    dir.write("Units/UnitUI.slk", &testdir::slk(&[&["unitUIID", "file"], &["hdum", "1"], &["hmdl", "war3mapImported\\Cliff"], &["hbad", "war3mapImported\\Broken.mdx"]]));
    let mdl = "Version { FormatVersion 800, }\nModel \"Cliff\" { }\nSequences 1 { Anim \"Stand\" { Interval { 0, 1000 }, } }\nGeoset {\n Vertices 3 { { 0, 0, 0 }, { 64, 0, 0 }, { 0, 64, 0 }, }\n Normals 3 { { 0, 0, 1 }, { 0, 0, 1 }, { 0, 0, 1 }, }\n TVertices 3 { { 0, 0 }, { 1, 0 }, { 0, 1 }, }\n VertexGroup { 0, 0, 0, }\n Faces 1 3 { Triangles { { 0, 1, 2 }, } }\n Groups 1 1 { Matrices { 0 }, }\n MaterialID 0,\n SelectionGroup 0,\n}\nMaterials 1 { Material { Layer { FilterMode None, static TextureID 0, } } }\nTextures 1 { Bitmap { Image \"\", ReplaceableId 1, } }\nBone \"b\" { ObjectId 0, GeosetId 0, GeosetAnimId None, }\nPivotPoints 1 { { 0, 0, 0 }, }\n";
    dir.write("war3mapImported/Cliff.mdl", mdl.as_bytes());
    dir.write("war3mapImported/Broken.mdl", b"Version { FormatVersion 800, }\nGeoset {\n Vertices 1 { { 0, 0 }, }\n}\n");
    let mut units = doo_rs::Units { version: 8, subversion: 11, layout: doo_rs::Layout::Classic, units: vec![] };
    for (id, x) in [(b"hdum", 0.0), (b"hdum", 64.0), (b"hmdl", 128.0), (b"hbad", 192.0)] {
        units.units.push(doo_rs::Unit::new(Rawcode(*id), x, 64.0, 0));
    }
    dir.write("war3mapUnits.doo", &units.to_bytes().unwrap());
    let game = wc3_server::game::Lookup { roots: vec![dir.path().to_path_buf()], ..Default::default() }.open().0;
    let types = Types::load(&game);
    let t = w3e_rs::parse(&testdir::terrain()).unwrap();
    let draw = crate::terrain::Draw::new(&t, &crate::terrain::Grounds { ids: vec![], blight: 0, cliff_ground: vec![] }, crate::terrain::tile_flags(&t), &|_| false, 0.0);
    let o = Objects::load(&game, &types, &draw);
    assert_eq!(o.notes, ["Models not in the game's files or the roots: 1.mdx"]);
    let paths: Vec<_> = o.models.iter().map(|m| (m.path.as_str(), m.error.as_str())).collect();
    // The dummies there all the same, nothing drawn.
    assert_eq!(paths, [("", ""), ("war3mapImported\\Cliff.mdl", ""), ("war3mapImported\\Broken.mdl", "war3mapImported\\Broken.mdl: MDL: line 3: a number expected, `}` found")]);
    assert_eq!((o.models[1].geosets.len(), o.models[0].instances.len() / INSTANCE, o.things.len()), (1, 2, 4));
}

#[test]
fn a_reforged_models_closest_level_of_detail_alone() {
    // A model of 900 and later: each geoset its level of detail.
    let geoset = |lod: u32| mdx_rs::Geoset {
        vertices: vec![[0.0; 3], [64.0, 0.0, 0.0], [0.0, 64.0, 0.0]],
        normals: vec![[0.0, 0.0, 1.0]; 3],
        face_types: vec![4],
        face_groups: vec![3],
        faces: vec![0, 1, 2],
        vertex_groups: vec![0; 3],
        matrix_groups: vec![1],
        matrix_indices: vec![0],
        uv_sets: vec![vec![[0.0; 2]; 3]],
        lod: Some((lod, Fixed::new(&format!("part_LOD{lod}"), 80))),
        ..Default::default()
    };
    let layer = mdx_rs::Layer { filter_mode: 1, shading: 0, texture_id: 0, texture_animation_id: u32::MAX, coord_id: 0, alpha: 1.0, rest: vec![] };
    let bytes = Mdx {
        chunks: vec![
            Chunk::Version(900),
            Chunk::Textures(vec![mdx_rs::Texture { replaceable_id: 1, path: Fixed::new("", 260), flags: 0 }]),
            Chunk::Materials(vec![Material { priority_plane: 0, flags: 0, shader: Some(Fixed::new("", 80)), layers: vec![layer] }]),
            Chunk::Geosets(vec![geoset(0), geoset(1), geoset(2)]),
        ],
    }
    .to_bytes()
    .unwrap();
    let (game, _) = Game::open(&[]);
    let (mut textures, mut texture_of) = (Vec::new(), HashMap::new());
    let m = load_model("a.mdx", &bytes, None, &[], &game, &mut textures, &mut texture_of);
    assert_eq!((m.error.as_str(), m.geosets.len()), ("", 1), "LOD 0 alone");
}

#[test]
fn a_random_object_is_world_editors_question_mark() {
    let dir = crate::testdir::TestDir::new("placed-random-art");
    dir.write("UI/WorldEditData.txt", b"[WorldEditMisc]\nRandomUnitScale=2.5\nRandomBuildingScale=5.0\nRandomItemScale=1.5\n\n[WorldEditArt]\nRandomUnitModel=Objects\\RandomObject\\RandomObject.mdl\n");
    let (game, _) = Game::open(&[dir.path().to_path_buf()]);
    let art = random_art(&game);
    assert_eq!(art.model.as_deref(), Some("Objects\\RandomObject\\RandomObject.mdx"));
    assert_eq!(art.scales, [2.5, 5.0, 1.5]);
    assert_eq!(art.scale(doo_rs::RandomKind::Item), 1.5);
    // Without the file, World Editor's own numbers.
    let (none, _) = Game::open(&[]);
    assert_eq!(random_art(&none), RandomArt { model: None, scales: [2.5, 5.0, 1.5] });
}

/// A doodad is picked by its triangles: through the empty part of a
/// big model's box (an arch's opening) the one behind it is met.
#[test]
fn a_doodad_is_picked_by_its_triangles_not_its_box() {
    let tri = |z: f32| Geoset { positions: vec![-1.0, -1.0, z, 1.0, -1.0, z, -1.0, 1.0, z], indices: vec![0, 1, 2], ..Default::default() };
    // In front (higher): a box 0..10 wide, its one triangle in a corner.
    let arch = Model { geosets: vec![Geoset { positions: vec![0.0, 0.0, 5.0, 1.0, 0.0, 5.0, 0.0, 1.0, 5.0, 10.0, 10.0, 0.0], indices: vec![0, 1, 2], ..Default::default() }], min: [0.0, 0.0, 0.0], max: [10.0, 10.0, 5.0], instances: vec![0.0; INSTANCE], ..Default::default() };
    let mut brick = Model { geosets: vec![tri(0.0)], min: [-1.0, -1.0, 0.0], max: [1.0, 1.0, 0.0], instances: vec![0.0; INSTANCE], ..Default::default() };
    brick.instances[..7].copy_from_slice(&[5.0, 5.0, -3.0, 0.0, 1.0, 1.0, 1.0]);
    let mut arch = arch;
    arch.instances[4..7].copy_from_slice(&[1.0, 1.0, 1.0]);
    let thing = |model, index| Thing { kind: Kind::Doodad, id: Rawcode(*b"LTlt"), index, player: None, world: [0.0; 3], model, instance: 0, helper: None };
    let o = Objects { models: vec![arch, brick], things: vec![thing(0, 0), thing(1, 1)], ..Default::default() };
    // Down through the arch's box where it has nothing: the brick.
    assert_eq!(o.pick([5.0, 5.0, 10.0], [0.0, 0.0, -1.0]).unwrap().index, 1);
    // Down onto the arch's triangle: the arch.
    assert_eq!(o.pick([0.2, 0.2, 10.0], [0.0, 0.0, -1.0]).unwrap().index, 0);
}

/// A thing with no mesh (a light) and one whose model isn't there get World
/// Editor's cube, never smaller than one of a thing not scaled; a huge one's
/// cube hides nothing in it: clicked, the inner first, then the outer.
#[test]
fn click_helpers_pick_what_has_no_mesh_the_inner_first() {
    let dir = TestDir::new("placed-helper");
    let mdl = |geosets: &str| format!("Version {{ FormatVersion 800, }}\nModel \"m\" {{ MinimumExtent {{ -64, -64, 0 }}, MaximumExtent {{ 64, 64, 128 }}, }}\nSequences 1 {{ Anim \"Stand\" {{ Interval {{ 0, 1000 }}, }} }}\n{geosets}");
    let cube = "Geoset {\n Vertices 3 { { -64, -64, 0 }, { 64, -64, 128 }, { -64, 64, 0 }, }\n Normals 3 { { 0, 0, 1 }, { 0, 0, 1 }, { 0, 0, 1 }, }\n TVertices 3 { { 0, 0 }, { 1, 0 }, { 0, 1 }, }\n VertexGroup { 0, 0, 0, }\n Faces 1 3 { Triangles { { 0, 1, 2 }, } }\n Groups 1 1 { Matrices { 0 }, }\n MaterialID 0,\n SelectionGroup 0,\n}\nMaterials 1 { Material { Layer { FilterMode None, static TextureID 0, } } }\nTextures 1 { Bitmap { Image \"\", ReplaceableId 1, } }\nBone \"b\" { ObjectId 0, GeosetId 0, GeosetAnimId None, }\nPivotPoints 1 { { 0, 0, 0 }, }\n";
    dir.write("Objects/Cube.mdl", mdl(cube).as_bytes());
    dir.write("Light.mdl", mdl("").as_bytes());
    dir.write("UI/WorldEditData.txt", b"[WorldEditMisc]\nClickHelperColor=96,255,255,255\nClickHelperScale=0.4\n[WorldEditArt]\nClickHelper=Objects\\Cube.mdl\n");
    dir.write("Doodads/Doodads.slk", &testdir::slk(&[&["doodID", "file", "numVar"], &["LLit", "Light", "1"], &["LGon", "Gone", "1"]]));
    let mut doodads = doo_rs::Doodads { version: 8, subversion: 11, layout: doo_rs::Layout::Classic, doodads: vec![], special_version: 0, specials: vec![] };
    for (id, x, scale) in [(b"LLit", 128.0, 0.01), (b"LLit", 128.0, 20.0), (b"LGon", 384.0, 1.0)] {
        let mut placement = doo_rs::Placement::new(Rawcode(*id), x, 128.0);
        placement.scale = [scale; 3];
        doodads.doodads.push(doo_rs::Doodad { placement, flags: 2, life: 100, item_table: -1, item_sets: vec![], number: 0, reforged: Default::default() });
    }
    dir.write("war3map.doo", &doodads.to_bytes().unwrap());
    let game = wc3_server::game::Lookup { roots: vec![dir.path().to_path_buf()], ..Default::default() }.open().0;
    assert_eq!(helper_art(&game), Some(Helper { model: "Objects\\Cube.mdx".into(), scale: 0.4, alpha: 96.0 / 255.0 }));
    let types = Types::load(&game);
    let t = w3e_rs::parse(&testdir::terrain()).unwrap();
    let draw = Draw { offset: [0.0, 0.0], ..crate::terrain::Draw::new(&t, &crate::terrain::Grounds { ids: vec![], blight: 0, cliff_ground: vec![] }, crate::terrain::tile_flags(&t), &|_| false, 0.0) };
    let o = Objects::load(&game, &types, &draw);
    let cubes = o.models.iter().find(|m| m.instances.get(13).is_some_and(|k| *k >= HELPER_KIND)).expect("the cubes");
    let sizes: Vec<f32> = cubes.instances.chunks(INSTANCE).map(|i| i[4] * 128.0).collect();
    assert_eq!(sizes, [0.4, 8.0, 0.4]);
    let layer = &cubes.geosets[0].layers[0];
    assert_eq!((layer.filter_mode, layer.alpha), (2, 96.0 / 255.0));
    let down = [0.0, 0.0, -1.0];
    let at = |x: f32, y: f32, helpers| o.hits([x, y, 30.0], down, &Pose::default(), helpers).iter().map(|t| t.index).collect::<Vec<_>>();
    assert_eq!(at(1.0, 1.0, true), [0, 1], "the small one within the huge one");
    assert_eq!(at(3.0, 1.0, true), [2, 1], "one whose model isn't there");
    assert_eq!(at(1.6, 1.6, true), [1], "the huge one alone");
    assert!(at(1.0, 1.0, false).is_empty(), "the cubes not shown");
}

/// What's animated is clicked where it's drawn now, not where its model has
/// it at rest: a bone that moves it, one turned to the camera, a geoset
/// hidden at the moment, each at its own place in the loop.
#[test]
fn an_animated_thing_is_picked_as_its_drawn_now() {
    let bone = |x: f32, kind: f32| [1.0, 0.0, 0.0, x, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, kind, 0.0, 0.0, 0.0];
    let quad = |skin: u8| Geoset {
        positions: vec![-1.0, -1.0, 0.0, 1.0, -1.0, 0.0, 1.0, 1.0, 0.0, -1.0, 1.0, 0.0],
        indices: vec![0, 1, 2, 0, 2, 3],
        skin: [skin, 0, 0, 0, 255, 0, 0, 0].repeat(4),
        ..Default::default()
    };
    // Two frames, one a second: at 0, then 10 to the right; its alpha 1 at
    // both.
    let anim = |frames: [[f32; 16]; 2], alpha: [f32; 2]| {
        let row = |k: usize| frames[k].into_iter().chain([1.0, 1.0, 1.0, alpha[k]]);
        Some(crate::anim::Baked { bones: 1, geosets: 1, texanims: 0, frames: 2, fps: 1.0, matrices: row(0).chain(row(1)).collect() })
    };
    let objects = |anim, loop_at: f32| {
        let mut instances = vec![0.0; INSTANCE];
        instances[4..7].copy_from_slice(&[1.0; 3]);
        instances[18] = loop_at;
        let m = Model { geosets: vec![quad(0)], min: [-1.0, -1.0, 0.0], max: [1.0, 1.0, 0.0], instances, anim, ..Default::default() };
        let reach = vec![Reach::of(&m)];
        Objects { models: vec![m], reach, things: vec![Thing { kind: Kind::Doodad, id: Rawcode(*b"LTlt"), index: 0, player: None, world: [0.0; 3], model: 0, instance: 0, helper: None }], ..Default::default() }
    };
    let pose = |time: f32| Pose { time, right: [1.0, 0.0, 0.0], up: [0.0, 0.0, 1.0], forward: [0.0, 1.0, 0.0], ..Default::default() };
    let down = |o: &Objects, x: f32, pose: Pose| !o.hits([x, 0.5, 9.0], [0.0, 0.0, -1.0], &pose, true).is_empty();
    let o = objects(anim([bone(0.0, 0.0), bone(10.0, 0.0)], [1.0; 2]), 0.0);
    assert!(down(&o, 0.0, pose(0.0)) && !down(&o, 10.0, pose(0.0)));
    assert!(!down(&o, 0.0, pose(1.0)) && down(&o, 10.0, pose(1.0)));
    assert!(down(&o, 5.0, pose(0.5)), "between two frames");
    assert!(down(&o, 10.0, pose(7.0)), "round the loop");
    assert!(down(&o, 0.0, Pose { still: true, ..pose(1.0) }), "not animated: the first frame");
    let o = objects(anim([bone(0.0, 0.0), bone(10.0, 0.0)], [1.0; 2]), 0.5);
    assert!(down(&o, 10.0, pose(0.0)), "half a loop on");
    let o = objects(anim([bone(0.0, 0.0), bone(0.0, 0.0)], [1.0, 0.0]), 0.0);
    assert!(down(&o, 0.0, pose(0.0)) && !down(&o, 0.0, pose(1.0)), "hidden now");
    // A billboard: flat on the ground in its model (its z its up), its x to
    // the camera and its y to the camera's right.
    let o = objects(anim([bone(0.0, 1.0), bone(0.0, 1.0)], [1.0; 2]), 0.0);
    let up = Pose { right: [1.0, 0.0, 0.0], up: [0.0, 1.0, 0.0], forward: [0.0, 0.0, -1.0], ..pose(0.0) };
    let from_front = |p| !o.hits([0.5, -9.0, 0.5], [0.0, 1.0, 0.0], &p, true).is_empty();
    assert!(from_front(up) && !down(&o, 0.0, up), "its x up to a camera over it: on its edge from there");
}

/// A box (of what has no mesh) hides nothing in it, but a wall seen in that box does: what's
/// behind the wall comes after it.
#[test]
fn nothing_behind_a_surface_before_it() {
    let model = |scale: f32, z: f32, size: [f32; 3], at: f32| {
        let mut instances = vec![0.0; INSTANCE];
        instances[..7].copy_from_slice(&[0.0, 0.0, z, 0.0, scale, scale, scale]);
        let [x, y, h] = size;
        Model { geosets: vec![Geoset { positions: vec![-x, -y, at, x, -y, at, 0.0, y, at], indices: vec![0, 1, 2], ..Default::default() }], min: [-x, -y, 0.0], max: [x, y, h], instances, ..Default::default() }
    };
    let thing = |kind, model| Thing { kind, id: Rawcode(*b"LTlt"), index: model, player: None, world: [0.0; 3], model, instance: 0, helper: None };
    // A box to 10 high, a wall's top at 5 in it, an item's small box under that.
    let mut models = vec![model(1.0, 0.0, [3.0, 3.0, 10.0], 0.0), model(1.0, 0.0, [20.0, 20.0, 5.0], 5.0), model(1.0, 1.0, [1.0, 1.0, 1.0], 0.0)];
    models[0].geosets.clear();
    let o = |things| Objects { models: models.clone(), things, ..Default::default() };
    let order = |o: &Objects| o.hits([0.0, 0.0, 30.0], [0.0, 0.0, -1.0], &Pose::default(), true).iter().map(|t| t.index).collect::<Vec<_>>();
    assert_eq!(order(&o(vec![thing(Kind::Unit, 0), thing(Kind::Doodad, 1), thing(Kind::Item, 2)])), [0, 1, 2]);
    assert_eq!(order(&o(vec![thing(Kind::Unit, 0), thing(Kind::Item, 2)])), [2, 0], "no wall: the one in the box");
}

/// Units and items too are met by their triangles: what's seen past one, in
/// its box, isn't hidden by it.
#[test]
fn a_unit_and_an_item_are_picked_by_their_triangles() {
    let mut instances = vec![0.0; INSTANCE];
    instances[4..7].copy_from_slice(&[1.0; 3]);
    // Half of its box's bottom.
    let m = Model { geosets: vec![Geoset { positions: vec![-1.0, -1.0, 0.0, 1.0, -1.0, 0.0, -1.0, 1.0, 0.0], indices: vec![0, 1, 2], ..Default::default() }], min: [-1.0, -1.0, 0.0], max: [1.0, 1.0, 2.0], instances, ..Default::default() };
    for kind in [Kind::Unit, Kind::Item] {
        let o = Objects { models: vec![m.clone()], things: vec![Thing { kind, id: Rawcode(*b"hfoo"), index: 0, player: None, world: [0.0; 3], model: 0, instance: 0, helper: None }], ..Default::default() };
        assert!(o.pick([-0.5, -0.5, 9.0], [0.0, 0.0, -1.0]).is_some(), "{kind:?}");
        assert!(o.pick([0.5, 0.5, 9.0], [0.0, 0.0, -1.0]).is_none(), "{kind:?}: in its box, beside it");
    }
}

/// A one-sided layer's triangle is picked from the side it's drawn on alone,
/// a mirrored thing's from the other, a two-sided one's from both.
#[test]
fn only_the_sides_drawn_are_picked() {
    let picked = |shading: u32, mirrored: bool, from: f32| {
        let mut instances = vec![0.0; INSTANCE];
        instances[4..7].copy_from_slice(&[if mirrored { -1.0 } else { 1.0 }, 1.0, 1.0]);
        let layers = vec![Layer { texture: -1, filter_mode: 0, shading, alpha: 1.0, hd: false, normal: -1, orm: -1, emissive: -1, team: -1, reflections: -1, texture_animation: -1, glow: false }];
        // Counter-clockwise from above.
        let g = Geoset { positions: vec![-1.0, -1.0, 0.0, 1.0, -1.0, 0.0, 0.0, 1.0, 0.0], indices: vec![0, 1, 2], layers, ..Default::default() };
        let m = Model { geosets: vec![g], min: [-1.0, -1.0, 0.0], max: [1.0, 1.0, 0.0], instances, ..Default::default() };
        let things = vec![Thing { kind: Kind::Unit, id: Rawcode(*b"hfoo"), index: 0, player: None, world: [0.0; 3], model: 0, instance: 0, helper: None }];
        Objects { models: vec![m], things, ..Default::default() }.pick([0.0, 0.0, from], [0.0, 0.0, -from.signum()]).is_some()
    };
    assert_eq!((picked(0, false, 9.0), picked(0, false, -9.0)), (true, false));
    assert_eq!((picked(0, true, 9.0), picked(0, true, -9.0)), (false, true));
    assert_eq!((picked(0x10, false, 9.0), picked(0x10, false, -9.0)), (true, true));
}

/// Where a thing's texture is clear nothing is met (a glow's square, a
/// leaf's corners); one clear all over has nothing to click.
#[test]
fn what_a_texture_doesnt_show_isnt_picked() {
    // Two texels: clear (and black), then solid.
    let texture = Texture { width: 2, height: 1, rgba: vec![0, 0, 0, 0, 255, 255, 255, 255], ..Default::default() };
    let clear = Texture { width: 1, height: 1, rgba: vec![0, 0, 0, 0], ..Default::default() };
    let model = |filter_mode: u32, texture_animation: i32, anim| {
        let mut instances = vec![0.0; INSTANCE];
        instances[4..7].copy_from_slice(&[1.0; 3]);
        let layers = vec![Layer { texture: 0, filter_mode, shading: 0, alpha: 1.0, hd: false, normal: -1, orm: -1, emissive: -1, team: -1, reflections: -1, texture_animation, glow: false }];
        let g = Geoset { positions: vec![-1.0, -1.0, 0.0, 1.0, -1.0, 0.0, 1.0, 1.0, 0.0, -1.0, 1.0, 0.0], uvs: vec![0.0, 0.0, 1.0, 0.0, 1.0, 1.0, 0.0, 1.0], indices: vec![0, 1, 2, 0, 2, 3], layers, ..Default::default() };
        Model { geosets: vec![g], min: [-1.0, -1.0, 0.0], max: [1.0, 1.0, 0.0], instances, anim, ..Default::default() }
    };
    let met = |m: Model| {
        let things = vec![Thing { kind: Kind::Unit, id: Rawcode(*b"hfoo"), index: 0, player: None, world: [0.0; 3], model: 0, instance: 0, helper: None }];
        let o = Objects { reach: vec![Reach::of(&m)], models: vec![m], textures: vec![texture.clone()], things, ..Default::default() };
        [-0.5, 0.5].map(|x| o.pick([x, 0.2, 9.0], [0.0, 0.0, -1.0]).is_some())
    };
    for (mode, want) in [(0, [true, true]), (1, [false, true]), (2, [false, true]), (3, [false, true])] {
        assert_eq!(met(model(mode, -1, None)), want, "filter mode {mode}");
    }
    // Its texture moved half its width.
    let anim = crate::anim::Baked { bones: 0, geosets: 1, texanims: 1, frames: 1, fps: 1.0, matrices: vec![1.0, 1.0, 1.0, 1.0, 0.5, 0.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0] };
    assert_eq!(met(model(2, 0, Some(anim))), [true, false]);
    assert!(shows(&model(2, -1, None), &[texture.clone()]) && !shows(&model(2, -1, None), &[clear.clone()]));
    assert!(shows(&model(0, -1, None), &[clear]), "opaque: its alpha says nothing");
}

/// A unit stands on what's walked on over the ground (a walkable
/// destructable's triangles, from either side, though clear; not an
/// unselectable geoset's, nor a doodad's), and what lies flat has a cube.
#[test]
fn a_unit_stands_on_a_platform() {
    let square = |z: f32, unselectable: bool| Geoset {
        positions: vec![-64.0, -64.0, z, 64.0, -64.0, z, 64.0, 64.0, z, -64.0, 64.0, z],
        // Its front below.
        indices: vec![0, 2, 1, 0, 3, 2],
        unselectable,
        layers: vec![Layer { texture: texture::NONE, filter_mode: 2, shading: 0, alpha: 0.0, hd: false, normal: -1, orm: -1, emissive: -1, team: -1, reflections: -1, texture_animation: -1, glow: false }],
        ..Default::default()
    };
    let mut instances = vec![0.0; INSTANCE];
    instances[..7].copy_from_slice(&[2.0, 1.0, 0.0, 0.0, 1.0 / 128.0, 1.0 / 128.0, 1.0 / 128.0]);
    let m = Model { geosets: vec![square(64.0, false), square(128.0, true)], min: [-64.0, -64.0, 64.0], max: [64.0, 64.0, 128.0], instances, ..Default::default() };
    let t = w3e_rs::parse(&testdir::terrain()).unwrap();
    let draw = crate::terrain::Draw::new(&t, &crate::terrain::Grounds { ids: vec![], blight: 0, cliff_ground: vec![] }, crate::terrain::tile_flags(&t), &|_| false, 0.0);
    let mut o = Objects { models: vec![m.clone()], platforms: vec![(0, 0)], ..Default::default() };
    let ground = ground_at(&draw, 2.0, 1.0);
    assert!(ground < 0.5);
    assert_eq!(o.standing_at(&draw, 2.0, 1.0), 0.5);
    assert_eq!(o.standing_at(&draw, 2.6, 1.0), ground_at(&draw, 2.6, 1.0), "beside it");
    o.models[0].instances[2] = -5.0;
    assert_eq!(o.standing_at(&draw, 2.0, 1.0), ground, "under the ground");
    assert_eq!(o.platform_hit([2.0, 1.0, 9.0], [0.0, 0.0, -1.0]), Some(13.5));
    // Flat: a carpet, however wide; not what's as thick.
    let carpet = Model { geosets: vec![square(0.0, false)], min: [-10.0, -12.0, 0.8], max: [10.0, 12.0, 0.8], ..Default::default() };
    assert_eq!(flat(&carpet, [20.0; 3]), Some(400.0));
    assert_eq!(flat(&m, [1.0; 3]), None);
}

/// One file is all the towers: each stands as its `animProps` say.
#[test]
fn a_unit_stands_by_its_required_animations() {
    let seq = |name: &str, start: u32| Sequence { name: Fixed::new(name, 80), start, end: start + 100, move_speed: 0.0, flags: 0, rarity: 0.0, sync_point: 0, extent: Extent::default() };
    let names = ["Birth", "Stand Ready Attack", "Stand Upgrade First Ready Attack", "Attack Stand  Ready Upgrade Second", "Stand Upgrade Second", "Portrait Upgrade Second"];
    let m = Mdx { chunks: vec![Chunk::Version(800), Chunk::Sequences(names.iter().enumerate().map(|(i, n)| seq(n, i as u32 * 1000)).collect())] };
    let of = |list: &str| stand(&m, &props_of(list)).map(|i| names[i]);
    assert_eq!(of("upgrade,first"), Some("Stand Upgrade First Ready Attack"));
    assert_eq!(of("Upgrade, Second"), Some("Stand Upgrade Second"));
    assert_eq!(of("swim"), Some("Stand Ready Attack"), "none has it: the plain one");
    assert_eq!(of(""), Some("Stand Ready Attack"));
    let turtle = Mdx { chunks: vec![Chunk::Version(800), Chunk::Sequences(vec![seq("Stand Swim", 0), seq("Stand - 2", 1000)])] };
    assert_eq!(stand(&turtle, &[]), Some(1), "nothing besides");
    // Two towers of one file: a model each, of its own animation.
    let dir = TestDir::new("placed-props");
    dir.write("Units/UnitUI.slk", &testdir::slk(&[&["unitUIID", "file"], &["hwtw", "Tower"], &["hctw", "Tower"], &["hgtw", "Tower"]]));
    dir.write("Units/HumanUnitFunc.txt", b"[hctw]\nAnimprops=upgrade,second\n[hgtw]\nAnimprops=upgrade,first\n");
    dir.write("Tower.mdx", &m.to_bytes().unwrap());
    let (game, _) = Game::open(&[dir.path().to_path_buf()]);
    let types = Types::load(&game);
    let mut o = Objects::default();
    let at = |o: &mut Objects, id: &str| o.ghost(&game, &types, 2, id, 0, 0.0).unwrap().0;
    let (watch, cannon, guard) = (at(&mut o, "hwtw"), at(&mut o, "hctw"), at(&mut o, "hgtw"));
    assert!(watch != cannon && cannon != guard && watch != guard);
    assert_eq!(at(&mut o, "hctw"), cannon);
}

/// Every unit of the game: how it stands (`WC3_GAME`; run by hand).
#[test]
#[ignore]
fn how_the_games_units_stand() {
    let (game, _) = Game::open(&[std::env::var("WC3_GAME").unwrap().into()]);
    let read = |f: &str| game.read(f).map(|(b, _)| wc3_server::document::decode(b));
    let names = w3abdhqtu_rs::ObjectNames::load(read, |k| k.to_string());
    let types = Types::load(&game);
    for id in names.of[&Kind::Unit].keys() {
        let Some(ModelOf { paths: Some(paths), props, .. }) = Rawcode::parse(id).and_then(|c| model_of(&types, c, 0, true)) else { continue };
        let Some(m) = read_model(&game, &paths[0]).and_then(|(_, b)| mdx_rs::parse_file(&b).ok()) else { continue };
        let name = |i: Option<usize>| i.map_or("-".to_string(), |i| m.sequences()[i].name.text().to_string());
        let first = m.sequences().iter().position(|s| s.name.text().to_ascii_lowercase().starts_with("stand"));
        let best = stand(&m, &props);
        if name(first) != name(best) {
            println!("{id} {props:?} {}: {} -> {}", paths[0], name(first), name(best));
        }
    }
}
