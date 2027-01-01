use super::*;

const MDL: &str = "Version {\n\tFormatVersion 800,\n}\nModel \"Box\" {\n\tBlendTime 150,\n}\nSequences 2 {\n\tAnim \"Walk\" {\n\t\tInterval { 0, 1000 },\n\t}\n\tAnim \"Stand\" {\n\t\tInterval { 2000, 3000 },\n\t\tNonLooping,\n\t}\n}\nTextures 1 {\n\tBitmap {\n\t\tImage \"\",\n\t\tReplaceableId 1,\n\t}\n}\nMaterials 1 {\n\tMaterial {\n\t\tLayer {\n\t\t\tFilterMode None,\n\t\t\tstatic TextureID 0,\n\t\t}\n\t}\n}\nGeoset {\n\tVertices 3 {\n\t\t{ 0, 0, 0 },\n\t\t{ 100, 0, 0 },\n\t\t{ 0, 100, 0 },\n\t}\n\tNormals 3 {\n\t\t{ 0, 0, 1 },\n\t\t{ 0, 0, 1 },\n\t\t{ 0, 0, 1 },\n\t}\n\tTVertices 3 {\n\t\t{ 0, 0 },\n\t\t{ 1, 0 },\n\t\t{ 0, 1 },\n\t}\n\tVertexGroup {\n\t\t0,\n\t\t0,\n\t\t0,\n\t}\n\tFaces 1 3 {\n\t\tTriangles {\n\t\t\t{ 0, 1, 2 },\n\t\t}\n\t}\n\tGroups 1 1 {\n\t\tMatrices { 0 },\n\t}\n\tMaterialID 0,\n\tSelectionGroup 0,\n}\nBone \"Root\" {\n\tObjectId 0,\n}\nPivotPoints 1 {\n\t{ 0, 0, 0 },\n}\n";

#[test]
fn a_model_shown_by_its_text() {
    let mut v = Viewer::default();
    // Stand by default (the second), then the first asked for.
    let (info, objects) = v.view(Path::new("/nowhere/Box.mdl"), MDL.as_bytes(), -1, 256);
    assert!(info.contains("\"sequence\":1") && info.contains("\"name\":\"Walk\"") && info.contains("\"looping\":false"), "{info}");
    assert!(info.contains("\"triangles\":1") && info.contains("\"replaceableId\":1"), "{info}");
    assert!(info.contains("\"materials\":[{\"priorityPlane\":0,\"layers\":[{\"filterMode\":0,\"texture\":0,\"alpha\":1,\"shading\":0,\"hd\":false,\"textureAnimation\":-1}]}]") && info.contains("\"geosetMaterials\":[0]"), "{info}");
    assert_eq!(objects.models.len(), 1);
    assert_eq!(objects.models[0].geosets.len(), 1);
    assert_eq!(objects.models[0].instances.len(), crate::placed::INSTANCE);
    let (info, _) = v.view(Path::new("/nowhere/Box.mdl"), MDL.as_bytes(), 0, 256);
    assert!(info.contains("\"sequence\":0") && info.contains("\"visibility\":[{\"alpha\":1,\"keys\":[],\"global\":false}]"), "{info}");
    // Its visibility keyed at 500 of Walk: hidden there.
    let (text, _) = v.edit(Path::new("/nowhere/Box.mdl"), r#"[{"op": "set_geoset_alpha", "geoset": 0, "frame": 500, "alpha": 0}]"#, MDL.as_bytes()).unwrap();
    let (info, _) = v.view_at(Path::new("/nowhere/Box.mdl"), text.as_bytes(), 0, 64, Some(600));
    assert!(info.contains("\"visibility\":[{\"alpha\":0,\"keys\":[0,500],\"global\":false}]"), "{info}");
    // A text that isn't a model: said.
    let (info, objects) = v.view(Path::new("/nowhere/Box.mdl"), b"Model {", -1, 256);
    assert!(info.contains("\"error\":\"MDL: line 1") && objects.models.is_empty(), "{info}");
}

#[test]
fn asked_and_answered_in_frames() {
    let mut v = Viewer::default();
    let mut body = Vec::new();
    for p in [&b"7"[..], b"/nowhere/Box.mdl", b"-1", b"256", MDL.as_bytes()] {
        body.extend_from_slice(&(p.len() as u32).to_le_bytes());
        body.extend_from_slice(p);
    }
    let frames = v.answer(&body);
    assert_eq!((frames[0][4], frames[1][4]), (INFO, 134));
    let parts = parts(&frames[0][5..]);
    assert_eq!(parts[0], b"7");
}


#[test]
fn the_bind_pose_and_its_bones() {
    let mut v = Viewer::default();
    let (info, objects) = v.view(Path::new("/nowhere/Box.mdl"), MDL.as_bytes(), BIND_POSE, 256);
    assert!(info.contains("\"sequence\":-2") && info.contains("\"bones\":[{\"name\":\"Root\",\"kind\":\"bone\",\"id\":0,\"parent\":null,\"pivot\":[0.0, 0.0, 0.0]}]"), "{info}");
    assert!(objects.models[0].anim.is_none());
}

#[test]
fn edited_by_operations() {
    let mut v = Viewer::default();
    let (text, said) = v.edit(Path::new("/nowhere/Box.mdl"), r#"[{"op": "transform_vertices", "geoset": 0, "vertices": [1], "translate": [0, 0, 7]}]"#, MDL.as_bytes()).unwrap();
    assert!(text.contains("{ 100, 0, 7 }"), "{text}");
    assert!(said.contains("1 vertices"), "{said}");
    let e = v.edit(Path::new("/nowhere/Box.mdl"), r#"[{"op": "delete_geoset", "index": 3}]"#, MDL.as_bytes()).unwrap_err();
    assert!(e.contains("operation 0") && e.contains("no geoset 3"), "{e}");
    // In frames.
    let mut body = Vec::new();
    for p in [&b"9"[..], b"/nowhere/Box.mdl", br#"[{"op": "flip_normals"}]"#, MDL.as_bytes()] {
        body.extend_from_slice(&(p.len() as u32).to_le_bytes());
        body.extend_from_slice(p);
    }
    let f = v.edit_answer(&body);
    let parts = parts(&f[5..]);
    assert_eq!((f[4], parts[0], parts[1]), (EDITED, &b"9"[..], &b"1"[..]));
}

/// Root turned 90 degrees about Z all through Stand (0-1000); Arm under
/// it, its pivot at x 10.
const ARM: &str = "Version {\n\tFormatVersion 800,\n}\nModel \"Arm\" {\n\tBlendTime 150,\n}\nSequences 1 {\n\tAnim \"Stand\" {\n\t\tInterval { 0, 1000 },\n\t}\n}\nBone \"Root\" {\n\tObjectId 0,\n\tRotation 2 {\n\t\tLinear,\n\t\t0: { 0, 0, 0.70710677, 0.70710677 },\n\t\t1000: { 0, 0, 0.70710677, 0.70710677 },\n\t}\n\tGeosetId None,\n\tGeosetAnimId None,\n}\nBone \"Arm\" {\n\tObjectId 1,\n\tParent 0,\n\tGeosetId None,\n\tGeosetAnimId None,\n}\nPivotPoints 2 {\n\t{ 0, 0, 0 },\n\t{ 10, 0, 0 },\n}\n";

#[test]
fn keys_set_by_drags_in_the_parents_space() {
    let mut v = Viewer::default();
    // Arm, turned with Root, is at (0, 10, 0) in the world.
    let (info, _) = v.view(Path::new("/nowhere/Arm.mdl"), ARM.as_bytes(), 0, 64);
    assert!(info.contains("\"skeleton\":{\"frames\":60,\"start\":0,\"end\":1000,\"step\":16.666666,\"offset\":0,\"points\":[0,0,0,"), "{info}");
    // At a frame exactly: one, there.
    let (info, objects) = v.view_at(Path::new("/nowhere/Arm.mdl"), ARM.as_bytes(), 0, 64, Some(517));
    // Root's keys (0, 1000) about it: Arm turned to (0, 10, 0).
    assert!(info.contains("\"skeleton\":{\"frames\":1,\"start\":0,\"end\":1000,\"step\":0,\"offset\":517,\"points\":[0,0,0,") && info.contains("\"at\":517"), "{info}");
    let pts = info.split("\"points\":[").nth(1).unwrap().split(']').next().unwrap();
    let arm: Vec<f32> = pts.split(',').skip(3).take(3).map(|x| x.parse().unwrap()).collect();
    assert!(arm[0].abs() < 1e-3 && (arm[1] - 10.0).abs() < 1e-3, "{arm:?}");
    assert!(objects.models[0].anim.as_ref().is_none_or(|a| a.frames == 1));
    // Moved +10 along the world's x at 500: its key, in Root's turned space, is (0, -10, 0).
    let (text, _) = v.edit(Path::new("/nowhere/Arm.mdl"), r#"[{"op": "key_move", "node": "Arm", "frame": 500, "by": [10, 0, 0]}]"#, ARM.as_bytes()).unwrap();
    let m = mdx_rs::mdl::parse(text.as_bytes()).unwrap();
    let t = m.bones()[1].node.translation().unwrap();
    let k = &t.keys[0];
    assert!(k.frame == 500 && k.value[0].abs() < 1e-4 && (k.value[1] + 10.0).abs() < 1e-4, "{:?}", k);
    // Turned 90 about the world's z, and scaled twice.
    let (text, said) = v.edit(Path::new("/nowhere/Arm.mdl"), r#"[{"op": "key_turn", "node": "Root", "frame": 500, "axis": [0, 0, 1], "angle": 90}, {"op": "key_scale", "node": "Arm", "frame": 500, "factor": 2}]"#, ARM.as_bytes()).unwrap();
    let m = mdx_rs::mdl::parse(text.as_bytes()).unwrap();
    let r = m.bones()[0].node.rotation().unwrap().keys.iter().find(|k| k.frame == 500).unwrap().value;
    assert!((r[2] - 1.0).abs() < 1e-4 && r[3].abs() < 1e-4, "{r:?} {said}");
    assert_eq!(m.bones()[1].node.scaling().unwrap().keys[0].value, [2.0; 3]);
    assert!(v.edit(Path::new("/nowhere/Arm.mdl"), r#"[{"op": "key_move", "node": "Arm", "frame": 5000, "by": [1, 0, 0]}]"#, ARM.as_bytes()).unwrap_err().contains("in no animation"));
    // The keys at a frame deleted: whichever tracks have one.
    let (text, said) = v.edit(Path::new("/nowhere/Arm.mdl"), r#"[{"op": "key_delete", "node": "Root", "frame": 1000}]"#, ARM.as_bytes()).unwrap();
    assert_eq!(mdx_rs::mdl::parse(text.as_bytes()).unwrap().bones()[0].node.rotation().unwrap().keys.len(), 1, "{said}");
    assert!(v.edit(Path::new("/nowhere/Arm.mdl"), r#"[{"op": "key_delete", "node": "Arm", "frame": 1000}]"#, ARM.as_bytes()).unwrap_err().contains("no key at 1000"));
}

#[test]
fn attachments_events_and_cameras_said() {
    let mdl = "Version {\n\tFormatVersion 800,\n}\nModel \"X\" {\n\tBlendTime 150,\n}\nSequences 1 {\n\tAnim \"Stand\" {\n\t\tInterval { 0, 1000 },\n\t}\n}\nBone \"Root\" {\n\tObjectId 0,\n\tTranslation 1 {\n\t\tLinear,\n\t\t0: { 0, 0, 5 },\n\t}\n\tGeosetId None,\n\tGeosetAnimId None,\n}\nAttachment \"Hand Right Ref\" {\n\tObjectId 1,\n\tParent 0,\n\tAttachmentID 0,\n}\nPivotPoints 2 {\n\t{ 0, 0, 0 },\n\t{ 10, 0, 60 },\n}\nCamera \"Portrait\" {\n\tPosition { 100, 0, 80 },\n\tFieldOfView 0.7853,\n\tFarClip 1000,\n\tNearClip 8,\n\tTarget {\n\t\tPosition { 0, 0, 60 },\n\t}\n}\n";
    let mut v = Viewer::default();
    let (info, _) = v.view_at(Path::new("/nowhere/X.mdl"), mdl.as_bytes(), 0, 64, Some(500));
    assert!(info.contains("\"extras\":[{\"name\":\"Hand Right Ref\",\"parent\":\"Root\",\"pivot\":[10.0, 0.0, 60.0],\"kind\":\"attachment\""), "{info}");
    // Its parent's matrix at 500: moved up 5.
    assert!(info.contains("\"extras\":[1,0,0,0,0,1,0,0,0,0,1,5]"), "{info}");
    assert!(info.contains("\"cameras\":[{\"name\":\"Portrait\",\"position\":[100.0, 0.0, 80.0],\"target\":[0.0, 0.0, 60.0]"), "{info}");
    assert!(info.contains("\"tileset\":\"L\",\"graphics\":\"\",\"gameModel\":null,\"shown\":\"file\",\"reforged\":false,\"replaceable\":[],\"light\":[]"), "{info}");
}

#[test]
fn exported_as_gltf_and_classic() {
    let mut v = Viewer::default();
    let (glb, _) = v.export(Path::new("/nowhere/Box.mdl"), "gltf", MDL.as_bytes()).unwrap();
    assert_eq!(&glb[..4], b"glTF");
    let (mdx, notes) = v.export(Path::new("/nowhere/Box.mdl"), "classic", MDL.as_bytes()).unwrap();
    assert_eq!((&mdx[..4], notes), (&b"MDLX"[..], vec!["already classic (800)".to_string()]));
    assert!(v.export(Path::new("/nowhere/Box.mdl"), "obj", MDL.as_bytes()).is_err());
}


#[test]
fn an_animation_played_over_another() {
    // Root turned 90 about Z in Stand (0-1000), not in Turn (2000-3000); Arm under it at x 10.
    let mdl = "Version {\n\tFormatVersion 800,\n}\nModel \"Arm\" {\n\tBlendTime 150,\n}\nSequences 2 {\n\tAnim \"Stand\" {\n\t\tInterval { 0, 1000 },\n\t}\n\tAnim \"Turn\" {\n\t\tInterval { 2000, 3000 },\n\t}\n}\nBone \"Root\" {\n\tObjectId 0,\n\tRotation 4 {\n\t\tLinear,\n\t\t0: { 0, 0, 0.70710677, 0.70710677 },\n\t\t1000: { 0, 0, 0.70710677, 0.70710677 },\n\t\t2000: { 0, 0, 0, 1 },\n\t\t3000: { 0, 0, 0, 1 },\n\t}\n\tGeosetId None,\n\tGeosetAnimId None,\n}\nBone \"Arm\" {\n\tObjectId 1,\n\tParent 0,\n\tGeosetId None,\n\tGeosetAnimId None,\n}\nPivotPoints 2 {\n\t{ 0, 0, 0 },\n\t{ 10, 0, 0 },\n}\n";
    let arm = |info: &str| -> Vec<f32> {
        let pts = info.split("\"points\":[").nth(1).unwrap().split(']').next().unwrap();
        pts.split(',').skip(3).take(3).map(|x| x.parse().unwrap()).collect()
    };
    let mut v = Viewer::default();
    let at = |v: &mut Viewer, layers: &str| v.view_layered(Path::new("/nowhere/Arm.mdl"), mdl.as_bytes(), 0, 64, Some(500), 'L', layers).0;
    let alone = arm(&at(&mut v, ""));
    assert!(alone[0].abs() < 1e-3 && (alone[1] - 10.0).abs() < 1e-3, "{alone:?}");
    // Turn over it, all of it: as Turn has it.
    let full = at(&mut v, r#"[{"sequence": 1, "weight": 1}]"#);
    assert!(full.contains("\"layers\":1"), "{full}");
    let a = arm(&full);
    assert!((a[0] - 10.0).abs() < 1e-3 && a[1].abs() < 1e-3, "{a:?}");
    // Half of it: half way round.
    let a = arm(&at(&mut v, r#"[{"sequence": 1, "weight": 0.5}]"#));
    assert!((a[0] - 7.071).abs() < 1e-2 && (a[1] - 7.071).abs() < 1e-2, "{a:?}");
    // On Arm alone (its subtree): Root as Stand has it.
    let a = arm(&at(&mut v, r#"[{"sequence": 1, "weight": 1, "root": "Arm"}]"#));
    assert!(a[0].abs() < 1e-3 && (a[1] - 10.0).abs() < 1e-3, "{a:?}");
}

#[test]
fn events_sounds_found_and_read() {
    let dir = std::env::temp_dir().join(format!("wc3-viewer-sounds-{}", std::process::id()));
    let game = dir.join("game");
    std::fs::create_dir_all(game.join("UI").join("SoundInfo")).unwrap();
    std::fs::create_dir_all(game.join("Units").join("Human").join("Footman")).unwrap();
    std::fs::write(game.join("UI/SoundInfo/AnimLookups.slk"), "ID;P\nC;Y1;X1;K\"AnimSoundEvent\"\nC;X2;K\"SoundLabel\"\nC;Y2;X1;K\"DFOO\"\nC;X2;K\"FootmanDeath\"\nE\n").unwrap();
    std::fs::write(game.join("UI/SoundInfo/AnimSounds.slk"), "ID;P\nC;Y1;X1;K\"SoundName\"\nC;X2;K\"FileNames\"\nC;X3;K\"DirectoryBase\"\nC;X4;K\"Volume\"\nC;X5;K\"Pitch\"\nC;X6;K\"PitchVariance\"\nC;Y2;X1;K\"FootmanDeath\"\nC;X2;K\"FootmanDeath.wav\"\nC;X3;K\"Units\\Human\\Footman\\\"\nC;X4;K127\nC;X5;K1\nC;X6;K0.1\nE\n").unwrap();
    // As the game may have it: a .flac for the .wav it names.
    std::fs::write(game.join("Units/Human/Footman/FootmanDeath.flac"), b"fLaC....").unwrap();
    std::fs::write(dir.join("wc3.bni"), format!("[project]\ngame=\"{}\"\n", game.display())).unwrap();
    let mdl = "Version {\n\tFormatVersion 800,\n}\nModel \"X\" {\n\tBlendTime 150,\n}\nSequences 1 {\n\tAnim \"Death\" {\n\t\tInterval { 0, 1000 },\n\t}\n}\nEventObject \"SNDxDFOO\" {\n\tObjectId 0,\n\tEventTrack 1 {\n\t\t100,\n\t}\n}\nPivotPoints 1 {\n\t{ 0, 0, 0 },\n}\n";
    let model = dir.join("X.mdl");
    let mut v = Viewer::default();
    let (info, _) = v.view(&model, mdl.as_bytes(), -1, 64);
    assert!(info.contains("\"sound\":{\"label\":\"FootmanDeath\",\"files\":[\"Units\\\\Human\\\\Footman\\\\FootmanDeath.wav\"],\"volume\":1,\"pitch\":1,\"variance\":0.1}"), "{info}");
    let mut body = Vec::new();
    for p in [&b"3"[..], model.to_string_lossy().as_bytes(), b"Units\\Human\\Footman\\FootmanDeath.wav"] {
        body.extend_from_slice(&(p.len() as u32).to_le_bytes());
        body.extend_from_slice(p);
    }
    let f = v.sound_answer(&body);
    let parts = parts(&f[5..]);
    assert_eq!((f[4], parts[1], parts[2]), (SOUNDED, &b"1"[..], &b"fLaC...."[..]));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn trees_and_cliffs_of_the_tileset() {
    let dir = std::env::temp_dir().join(format!("wc3-viewer-replaceable-{}", std::process::id()));
    let game = dir.join("game");
    std::fs::create_dir_all(game.join("Units")).unwrap();
    std::fs::create_dir_all(game.join("TerrainArt")).unwrap();
    // Lordaeron Summer's tree (31, L alone), Winter's (W alone) and its snowy one (W and N); Ashenvale's (32).
    std::fs::write(
        game.join("Units/DestructableData.slk"),
        "ID;P\nC;Y1;X1;K\"DestructableID\"\nC;X2;K\"tilesets\"\nC;X3;K\"texID\"\nC;X4;K\"texFile\"\n\
         C;Y2;X1;K\"LTlt\"\nC;X2;K\"L\"\nC;X3;K31\nC;X4;K\"ReplaceableTextures\\LordaeronTree\\LordaeronSummerTree\"\n\
         C;Y3;X1;K\"WTst\"\nC;X2;K\"W,N\"\nC;X3;K31\nC;X4;K\"ReplaceableTextures\\LordaeronTree\\LordaeronSnowTree\"\n\
         C;Y4;X1;K\"WTtw\"\nC;X2;K\"W\"\nC;X3;K31\nC;X4;K\"ReplaceableTextures\\LordaeronTree\\LordaeronWinterTree\"\n\
         C;Y5;X1;K\"ATtr\"\nC;X2;K\"A\"\nC;X3;K32\nC;X4;K\"ReplaceableTextures\\AshenvaleTree\\AshenTree\"\nE\n",
    )
    .unwrap();
    std::fs::write(
        game.join("TerrainArt/CliffTypes.slk"),
        "ID;P\nC;Y1;X1;K\"cliffID\"\nC;X2;K\"texDir\"\nC;X3;K\"texFile\"\nC;Y2;X1;K\"CLdi\"\nC;X2;K\"ReplaceableTextures\\Cliff\"\nC;X3;K\"Cliff0\"\nC;Y3;X1;K\"CNdi\"\nC;X2;K\"ReplaceableTextures\\Cliff\"\nC;X3;K\"Cliff2\"\nE\n",
    )
    .unwrap();
    std::fs::write(dir.join("wc3.bni"), format!("[project]\ngame=\"{}\"\n", game.display())).unwrap();
    let file = dir.join("Tree.mdl");
    let mut v = Viewer::default();
    assert_eq!(v.replaceables(&file, 'L', &[31, 11]), [(31, "ReplaceableTextures\\LordaeronTree\\LordaeronSummerTree".to_string()), (11, "ReplaceableTextures\\Cliff\\Cliff0".to_string())]);
    // Winter's own before the one it shares with Northrend.
    assert_eq!(v.replaceables(&file, 'W', &[31]), [(31, "ReplaceableTextures\\LordaeronTree\\LordaeronWinterTree".to_string())]);
    assert_eq!(v.replaceables(&file, 'N', &[31, 11]), [(31, "ReplaceableTextures\\LordaeronTree\\LordaeronSnowTree".to_string()), (11, "ReplaceableTextures\\Cliff\\Cliff2".to_string())]);
    // A tileset without a tree of it: another's.
    assert_eq!(v.replaceables(&file, 'L', &[32]), [(32, "ReplaceableTextures\\AshenvaleTree\\AshenTree".to_string())]);
    // In no project: nothing, till a game is chosen for such files; a
    // project's own game stays its.
    std::fs::remove_file(dir.join("wc3.bni")).unwrap();
    let summer = [(31, "ReplaceableTextures\\LordaeronTree\\LordaeronSummerTree".to_string())];
    assert_eq!(v.replaceables(&file, 'L', &[31]), []);
    let chosen = game.display().to_string();
    v.outside(&[&(chosen.len() as u32).to_le_bytes()[..], chosen.as_bytes()].concat());
    assert_eq!(v.replaceables(&file, 'L', &[31]), summer);
    assert_eq!(v.game(&file).1, "");
    std::fs::write(dir.join("wc3.bni"), "[project]\n").unwrap();
    assert_eq!(v.replaceables(&file, 'L', &[31]), []);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_games_model_of_its_name() {
    let dir = std::env::temp_dir().join(format!("wc3-viewer-graphics-{}", std::process::id()));
    let game = dir.join("game");
    std::fs::create_dir_all(game.join("Units").join("X")).unwrap();
    std::fs::create_dir_all(dir.join("work").join("Units").join("X")).unwrap();
    let named = |n: &str| MDL.replace("Model \"Box\"", &format!("Model \"{n}\""));
    let theirs = mdx_rs::mdl::to_mdx(named("Theirs").as_bytes()).unwrap();
    std::fs::write(game.join("Units/X/X.mdx"), theirs).unwrap();
    std::fs::write(dir.join("wc3.bni"), format!("[project]\ngame=\"{}\"\n", game.display())).unwrap();
    let file = dir.join("work/Units/X/X.mdl");
    let mine = named("Mine");
    let mut v = Viewer::default();
    let (info, _) = v.view(&file, mine.as_bytes(), -1, 64);
    assert!(info.contains("\"name\":\"Mine\"") && info.contains("\"graphics\":\"\",\"gameModel\":\"Units\\\\X\\\\X.mdl\",\"shown\":\"file\""), "{info}");
    v.hd = Some(true);
    let (info, _) = v.view(&file, mine.as_bytes(), -1, 64);
    v.hd = None;
    assert!(info.contains("\"name\":\"Theirs\"") && info.contains("\"graphics\":\"hd\"") && info.contains("\"shown\":\"game\""), "{info}");
    std::fs::remove_dir_all(&dir).unwrap();
}


#[test]
fn the_games_files_listed_read_and_shown_small() {
    let dir = std::env::temp_dir().join(format!("wc3-viewer-storage-{}", std::process::id()));
    let game = dir.join("game");
    std::fs::create_dir_all(game.join("Textures")).unwrap();
    std::fs::write(game.join("Textures/Red.tga"), {
        let mut t = vec![0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 200, 0, 100, 0, 32, 8];
        t.extend(std::iter::repeat_n([0u8, 0, 255, 255], 200 * 100).flatten());
        t
    })
    .unwrap();
    std::fs::write(game.join("Units.txt"), b"[x]").unwrap();
    std::fs::write(dir.join("wc3.bni"), format!("[project]\ngame=\"{}\"\n", game.display())).unwrap();
    let manifest = dir.join("wc3.bni");
    let ask = |v: &mut Viewer, kind: u8, more: &[&[u8]]| {
        let mut body = Vec::new();
        for p in [&b"1"[..], manifest.to_string_lossy().as_bytes(), b""].iter().chain(more) {
            body.extend_from_slice(&(p.len() as u32).to_le_bytes());
            body.extend_from_slice(p);
        }
        let f = v.storage_answer(kind, &body);
        (f[4], parts(&f[5..]).into_iter().map(|p| p.to_vec()).collect::<Vec<_>>())
    };
    let mut v = Viewer::default();
    let (k, p) = ask(&mut v, LIST, &[]);
    assert_eq!((k, String::from_utf8_lossy(&p[1]).into_owned()), (LISTED, "Textures\\Red.tga\nUnits.txt".to_string()));
    let (k, p) = ask(&mut v, READ, &[b"Units.txt"]);
    assert_eq!((k, p[1].as_slice(), p[2].as_slice()), (READ_ANSWER, &b"1"[..], &b"[x]"[..]));
    // The game's own: no file of the map's.
    assert_eq!(p.get(3).map(Vec::as_slice), Some(&b""[..]));
    // One of a root's: which file it is.
    let inside = dir.join("inside");
    std::fs::create_dir_all(inside.join("root/Models")).unwrap();
    std::fs::write(inside.join("root/Models/Own.txt"), b"[y]").unwrap();
    std::fs::write(inside.join("wc3.bni"), format!("[project]\ngame=\"{}\"\n\n[map]\nroot=root\n", game.display())).unwrap();
    let body: Vec<u8> = [&b"1"[..], inside.join("wc3.bni").to_string_lossy().as_bytes(), b"", b"models\\own.txt"].iter().flat_map(|p| [&(p.len() as u32).to_le_bytes()[..], p].concat()).collect();
    let f = v.storage_answer(READ, &body);
    let q: Vec<Vec<u8>> = parts(&f[5..]).into_iter().map(|p| p.to_vec()).collect();
    assert_eq!((q[1].as_slice(), q[2].as_slice()), (&b"1"[..], &b"[y]"[..]));
    assert!(Path::new(&String::from_utf8_lossy(&q[3]).into_owned()).ends_with("root/Models/Own.txt"));
    // The project's game alone (a preview's): nothing of its map's, nor of
    // a folder put over the game; the next question as ever.
    std::fs::write(game.join("War3.mpq"), b"").unwrap();
    std::fs::create_dir_all(inside.join("over")).unwrap();
    for at in ["root", "over"] {
        std::fs::write(inside.join(at).join("Units.txt"), at).unwrap();
    }
    std::fs::write(inside.join("wc3.bni"), format!("[project]\ngame=\"{}\"\ngame=over\n\n[map]\nroot=root\n", game.display())).unwrap();
    let mut units = |graphics: &str, by: &str| {
        let body: Vec<u8> = [&b"1"[..], by.as_bytes(), graphics.as_bytes(), b"Units.txt"].iter().flat_map(|p| [&(p.len() as u32).to_le_bytes()[..], p].concat()).collect();
        String::from_utf8_lossy(parts(&v.storage_answer(READ, &body)[5..])[2]).into_owned()
    };
    let (alone, own) = (format!("game:{}", inside.display()), inside.join("wc3.bni").display().to_string());
    assert_eq!([units("", &own), units(&alone, &own), units("", &own)], ["root", "[x]", "root"]);
    // A model anywhere else, with that game's files.
    assert_eq!(units(&alone, "/nowhere/Own.mdx"), "[x]");
    // Asked by a model: a texture beside it by its name, when no layer has it.
    std::fs::write(inside.join("root/Models/Skin.BLP"), b"s").unwrap();
    let mut read = |by: &str| {
        let body: Vec<u8> = [&b"1"[..], inside.join(by).to_string_lossy().as_bytes(), b"", b"Textures\\skin.tga"].iter().flat_map(|p| [&(p.len() as u32).to_le_bytes()[..], p].concat()).collect();
        parts(&v.storage_answer(READ, &body)[5..]).into_iter().map(|p| p.to_vec()).collect::<Vec<_>>()
    };
    let q = read("root/Models/Own.mdx");
    assert_eq!((q[1].as_slice(), q[2].as_slice()), (&b"1"[..], &b"s"[..]));
    assert!(String::from_utf8_lossy(&q[3]).ends_with("Skin.BLP"));
    assert_eq!(read("wc3.bni")[1], b"0");
    // A doodad's model without its number: those there are.
    for n in ["Flower0.mdx", "Flower1.mdx"] {
        std::fs::write(game.join(n), b"MDLX").unwrap();
    }
    let (k, p) = ask(&mut v, READ, &[b"Flower.mdx"]);
    assert_eq!((k, p[1].as_slice(), String::from_utf8_lossy(&p[3]).into_owned()), (READ_ANSWER, &b"0"[..], "Flower0.mdx\nFlower1.mdx".to_string()));
    let (_, p) = ask(&mut v, READ, &[b"None.mdx"]);
    assert_eq!((p[1].as_slice(), p[3].as_slice()), (&b"0"[..], &b""[..]));
    // 200 by 100, at most 64: 50 by 25.
    let (k, p) = ask(&mut v, THUMB, &[b"Textures\\Red.tga", b"64"]);
    assert_eq!((k, &p[2][16..24]), (THUMBED, &[0, 0, 0, 50, 0, 0, 0, 25][..]));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn bones_nothing_seen_hangs_on() {
    let node = |id: u32, parent: u32| mdx_rs::Node { name: mdx_rs::Fixed::new("", 80), object_id: id, parent_id: parent, flags: 0, tracks: Vec::new() };
    // 0 > 1 (the body's), 0 > 2 (a helper on it, of nothing); 5 > 6 (the other's), 5 > 7 (a helper there); 9 alone.
    let all = [node(0, u32::MAX), node(1, 0), node(2, 0), node(5, u32::MAX), node(6, 5), node(7, 5), node(9, u32::MAX)];
    let nodes: Vec<&mdx_rs::Node> = all.iter().collect();
    let on = |ids: &[u32]| mdx_rs::Geoset { matrix_indices: ids.to_vec(), ..Default::default() };
    let under = super::worn(&[on(&[1]), on(&[6])], &nodes, 800);
    assert_eq!(under, [vec![0], vec![0], vec![], vec![1], vec![1], vec![], vec![]]);
    assert_eq!(super::unseen(&nodes, &under, &[true, false]), [3, 4, 5]);
    assert!(super::unseen(&nodes, &under, &[true, true]).is_empty());
}
