use super::*;

fn json_of(glb: &[u8]) -> Value {
    assert_eq!(&glb[..4], b"glTF");
    let len = u32::from_le_bytes(glb[12..16].try_into().unwrap()) as usize;
    serde_json::from_slice(&glb[20..20 + len]).unwrap()
}

#[test]
fn a_model_as_gltf() {
    let mdl = "Version {\n\tFormatVersion 800,\n}\nModel \"Box\" {\n\tBlendTime 150,\n}\nSequences 1 {\n\tAnim \"Stand\" {\n\t\tInterval { 0, 1000 },\n\t}\n}\nTextures 1 {\n\tBitmap {\n\t\tImage \"\",\n\t\tReplaceableId 1,\n\t}\n}\nMaterials 1 {\n\tMaterial {\n\t\tLayer {\n\t\t\tFilterMode Transparent,\n\t\t\tTwoSided,\n\t\t\tstatic TextureID 0,\n\t\t}\n\t}\n}\nGeoset {\n\tVertices 3 {\n\t\t{ 0, 0, 0 },\n\t\t{ 100, 0, 0 },\n\t\t{ 0, 100, 0 },\n\t}\n\tNormals 3 {\n\t\t{ 0, 0, 1 },\n\t\t{ 0, 0, 1 },\n\t\t{ 0, 0, 1 },\n\t}\n\tTVertices 3 {\n\t\t{ 0, 0 },\n\t\t{ 1, 0 },\n\t\t{ 0, 1 },\n\t}\n\tVertexGroup {\n\t\t0,\n\t\t0,\n\t\t0,\n\t}\n\tFaces 1 3 {\n\t\tTriangles {\n\t\t\t{ 0, 1, 2 },\n\t\t}\n\t}\n\tGroups 1 1 {\n\t\tMatrices { 0 },\n\t}\n\tMaterialID 0,\n\tSelectionGroup 0,\n}\nBone \"Root\" {\n\tObjectId 0,\n\tRotation 2 {\n\t\tLinear,\n\t\t0: { 0, 0, 0, 1 },\n\t\t1000: { 0, 0, 0.70710677, 0.70710677 },\n\t}\n\tGeosetId 0,\n\tGeosetAnimId None,\n}\nAttachment \"Origin Ref\" {\n\tObjectId 1,\n\tParent 0,\n\tAttachmentID 0,\n}\nPivotPoints 2 {\n\t{ 0, 0, 10 },\n\t{ 0, 0, 50 },\n}\n";
    let m = mdx_rs::mdl::parse(mdl.as_bytes()).unwrap();
    let (game, _) = wc3_server::game::Lookup::default().open();
    let (glb, notes) = export(&m, &game).unwrap();
    let doc = json_of(&glb);
    assert_eq!(u32::from_le_bytes(glb[8..12].try_into().unwrap()) as usize, glb.len());
    // Root, mesh, Root bone, its attachment under it at its pivot.
    let names: Vec<&str> = doc["nodes"].as_array().unwrap().iter().map(|n| n["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["Box", "Mesh", "Root", "Origin Ref"]);
    assert_eq!(doc["nodes"][2]["translation"], json!([0.0, 0.0, 10.0]));
    assert_eq!(doc["nodes"][3]["translation"], json!([0.0, 0.0, 40.0]));
    assert_eq!(doc["nodes"][2]["children"], json!([3]));
    // The material: masked, two-sided, team colour alone red.
    let mat = &doc["materials"][0];
    assert_eq!((mat["alphaMode"].as_str(), mat["doubleSided"].as_bool()), (Some("MASK"), Some(true)));
    assert_eq!(mat["pbrMetallicRoughness"]["baseColorFactor"][0], json!(1.0));
    // Skinned to Root; its inverse bind the pivot taken back.
    let prim = &doc["meshes"][0]["primitives"][0];
    assert!(prim["attributes"]["JOINTS_0"].is_number() && prim["attributes"]["WEIGHTS_0"].is_number());
    assert_eq!(doc["skins"][0]["joints"], json!([2, 3]));
    // Stand: Root's rotation, 31 samples over a second.
    let anim = &doc["animations"][0];
    assert_eq!(anim["name"], "Stand");
    assert_eq!(anim["channels"][0]["target"], json!({"node": 2, "path": "rotation"}));
    let input = anim["samplers"][0]["input"].as_u64().unwrap() as usize;
    assert_eq!(doc["accessors"][input]["count"], 31);
    assert_eq!(doc["accessors"][input]["max"], json!([1.0]));
    assert!(notes.is_empty(), "{notes:?}");
}

/// The game's Footman and a Reforged one, as glTF into GLTF_OUT (for a
/// look with a validator).
#[test]
#[ignore]
fn game_models_as_gltf() {
    let Some(out) = std::env::var_os("GLTF_OUT") else { return };
    let out = std::path::PathBuf::from(out);
    let (classic, _) = wc3_server::game::Game::open(&[std::path::PathBuf::from("/Volumes/TrascendSSD/Work/War3.mpq/extract")]);
    let m = mdx_rs::parse_file(&std::fs::read("/Volumes/TrascendSSD/Work/War3.mpq/extract/Units/Human/Footman/Footman.mdx").unwrap()).unwrap();
    let (glb, notes) = export(&m, &classic).unwrap();
    std::fs::write(out.join("Footman.glb"), glb).unwrap();
    eprintln!("Footman: {notes:?}");
    let lookup = wc3_server::game::Lookup { game: vec!["/Volumes/TrascendSSD/Warcraft III".into()], hd: true, ..Default::default() };
    let (hd, _) = lookup.open();
    if let Some((_, bytes)) = crate::placed::read_model(&hd, "Units\\Human\\Footman\\Footman.mdx") {
        let m = mdx_rs::parse_file(&bytes).unwrap();
        let (glb, notes) = export(&m, &hd).unwrap();
        std::fs::write(out.join("FootmanHD.glb"), glb).unwrap();
        eprintln!("Footman HD (v{}): {notes:?}", m.version());
    }
}
