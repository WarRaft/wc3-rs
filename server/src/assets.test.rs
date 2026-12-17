use super::*;
use wc3_build::assets::key_of;

const BOX: &str = "Version {\n\tFormatVersion 800,\n}\nModel \"Box\" {\n\tBlendTime 150,\n}\nTextures 1 {\n\tBitmap {\n\t\tImage \"a.tga\",\n\t}\n}\n";

/// An element written in a project's map, read through its layers, built
/// in; what isn't downloaded said by the build; a root's own file over it.
#[test]
fn in_a_project() {
    let tmp = crate::project::tests::TempDir::new("assets");
    let root = tmp.0.clone();
    std::fs::create_dir_all(root.join("map")).unwrap();
    std::fs::write(root.join("wc3.bni"), "[map]\nroot=map\n[build]\n").unwrap();
    std::fs::write(root.join("map/war3map.j"), "function main takes nothing returns nothing\nendfunction\nfunction config takes nothing returns nothing\nendfunction\n").unwrap();
    let project = || crate::project::load(&root, "[map]\nroot=map\n[build]\n").0;

    let mut m = mdx_rs::mdl::parse(BOX.as_bytes()).unwrap();
    mdx_rs::parts::undress(&mut m);
    let bare = m.to_bytes().unwrap();
    let model = format!("{}.mdx", key_of("mdx", &bare).unwrap());
    let mut tga = vec![0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 1, 0, 32, 8];
    tga.extend([1, 2, 3, 255]);
    let skin = format!("{}.tga", key_of("tga", &tga).unwrap());

    let (file, paths) = add(&project(), &format!("[Units\\Box.mdx]\nmodel = {model}\n0 = {skin}\n")).unwrap();
    assert_eq!((file, paths), (root.join("map/assets.bni"), vec!["Units\\Box.mdx".to_string()]));
    assert_eq!(lacks(&read(&project()).unwrap().0).len(), 2);
    let errors = crate::build::build(&project(), None).unwrap_err();
    assert!(errors.len() == 2 && errors[0].contains("isn't downloaded"), "{errors:?}");

    kept().put(&model, &bare).unwrap();
    kept().put(&skin, &tga).unwrap();
    let (game, _) = crate::game::Lookup::of(&project()).open();
    let named = |b: &[u8]| mdx_rs::parts::files(&mdx_rs::parse(b).unwrap())[0].1.clone();
    assert_eq!(named(&game.read_resource("units/box.mdl").unwrap().1), skin);
    assert!(game.names().iter().any(|n| n == "Units\\Box.mdx"));

    let built = crate::build::build(&project(), None).unwrap();
    let map = storm_rs::MpqArchive::open(&built.out).unwrap();
    assert_eq!(named(&map.read_file("Units\\Box.mdx").unwrap()), skin);
    assert_eq!(map.read_file(&skin).unwrap(), tga);

    std::fs::create_dir_all(root.join("map/Units")).unwrap();
    std::fs::write(root.join("map/Units/Box.mdx"), "mine").unwrap();
    let built = crate::build::build(&project(), None).unwrap();
    assert_eq!(storm_rs::MpqArchive::open(&built.out).unwrap().read_file("Units\\Box.mdx").unwrap(), b"mine");
    assert!(built.notes.iter().any(|n| n.contains("the root's file")));
    std::fs::remove_dir_all(kept().0).unwrap();
}
