use super::*;

const MDL: &str = "Version {\n\tFormatVersion 800,\n}\nModel \"Box\" {\n\tBlendTime 150,\n}\nSequences 2 {\n\tAnim \"Walk\" {\n\t\tInterval { 0, 1000 },\n\t}\n\tAnim \"Stand\" {\n\t\tInterval { 2000, 3000 },\n\t\tNonLooping,\n\t}\n}\nTextures 1 {\n\tBitmap {\n\t\tImage \"\",\n\t\tReplaceableId 1,\n\t}\n}\nMaterials 1 {\n\tMaterial {\n\t\tLayer {\n\t\t\tFilterMode None,\n\t\t\tstatic TextureID 0,\n\t\t}\n\t}\n}\nGeoset {\n\tVertices 3 {\n\t\t{ 0, 0, 0 },\n\t\t{ 100, 0, 0 },\n\t\t{ 0, 100, 0 },\n\t}\n\tNormals 3 {\n\t\t{ 0, 0, 1 },\n\t\t{ 0, 0, 1 },\n\t\t{ 0, 0, 1 },\n\t}\n\tTVertices 3 {\n\t\t{ 0, 0 },\n\t\t{ 1, 0 },\n\t\t{ 0, 1 },\n\t}\n\tVertexGroup {\n\t\t0,\n\t\t0,\n\t\t0,\n\t}\n\tFaces 1 3 {\n\t\tTriangles {\n\t\t\t{ 0, 1, 2 },\n\t\t}\n\t}\n\tGroups 1 1 {\n\t\tMatrices { 0 },\n\t}\n\tMaterialID 0,\n\tSelectionGroup 0,\n}\nBone \"Root\" {\n\tObjectId 0,\n}\nPivotPoints 1 {\n\t{ 0, 0, 0 },\n}\n";

#[test]
fn a_model_shown_by_its_text() {
    let mut v = Viewer::default();
    // Stand by default (the second), then the first asked for.
    let (info, objects) = v.view(Path::new("/nowhere/Box.mdl"), MDL.as_bytes(), -1, 256);
    assert!(info.contains("\"sequence\":1") && info.contains("\"name\":\"Walk\"") && info.contains("\"looping\":false"), "{info}");
    assert!(info.contains("\"triangles\":1") && info.contains("\"replaceableId\":1"), "{info}");
    assert_eq!(objects.models.len(), 1);
    assert_eq!(objects.models[0].geosets.len(), 1);
    assert_eq!(objects.models[0].instances.len(), crate::placed::INSTANCE);
    let (info, _) = v.view(Path::new("/nowhere/Box.mdl"), MDL.as_bytes(), 0, 256);
    assert!(info.contains("\"sequence\":0"), "{info}");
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
