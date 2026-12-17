use super::*;
use wc3_build::assets::key_of;

const BOX: &str = "Version {\n\tFormatVersion 800,\n}\nModel \"Box\" {\n\tBlendTime 150,\n}\nTextures 1 {\n\tBitmap {\n\t\tImage \"a.tga\",\n\t}\n}\n";

/// An element written in a project's map, read through its layers; a
/// build without its files, and a compatible one with them.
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
    let model = key_of(&bare).unwrap();
    let mut tga = vec![0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 1, 0, 32, 8];
    tga.extend([1, 2, 3, 255]);
    let skin = key_of(&tga).unwrap();

    let (file, new) = add(&project(), &format!("[model]\nname=Box\nhash={model}\ntextures={skin}\n")).unwrap();
    let at = new[0].reference();
    assert_eq!((file, new.len()), (root.join("map/assets.bni"), 1));
    // The same again: there already. Another by its name: numbered.
    assert_eq!(add(&project(), &format!("[model]\nname=B\nhash={model}\ntextures={skin}\n")).unwrap().1[0].name.as_deref(), Some("Box"));
    assert_eq!(add(&project(), &format!("[model]\nname=Box\nhash={model}\n")).unwrap().1[0].name.as_deref(), Some("Box 2"));
    let list = read(&project()).unwrap().0;
    assert_eq!((list.len(), catalog(&list).lacks().len()), (2, 2));
    std::fs::write(root.join("map/war3mapUnits.txt"), format!("[hfoo]\nfile={at}\n")).unwrap();

    // For wc3-run: its assets.bni alone, downloaded or not.
    let built = crate::build::build(&project(), None).unwrap();
    let map = storm_rs::MpqArchive::open(&built.out).unwrap();
    assert!(map.read_file("assets.bni").is_ok() && map.read_file(&format!("{at}.mdx")).is_err());
    assert!(!built.errors.iter().any(|e| e.contains("bundle:")), "{:?}", built.errors);
    std::fs::write(root.join("map/war3mapUnits.txt"), format!("[hfoo]\nfile=bundle:{skin}\n")).unwrap();
    assert!(crate::build::build(&project(), None).unwrap().errors.iter().any(|e| e.contains(&skin)), "a reference to nothing is said");

    let compatible = || crate::project::load(&root, "[map]\nroot=map\n[build]\ncompatible=1\n").0;
    let errors = crate::build::build(&compatible(), None).unwrap_err();
    assert!(errors.len() == 2 && errors[0].contains("isn't downloaded"), "{errors:?}");
    kept().put(&model, &bare).unwrap();
    kept().put(&skin, &tga).unwrap();
    let (game, _) = crate::game::Lookup::of(&project()).open();
    let named = |b: &[u8]| mdx_rs::parts::files(&mdx_rs::parse(b).unwrap())[0].1.clone();
    assert_eq!(named(&game.read_resource(&format!("{at}.mdl")).unwrap().1), format!("{skin}.tga"));
    assert!(game.names().iter().any(|n| *n == format!("{at}.mdx")));

    let built = crate::build::build(&compatible(), None).unwrap();
    let map = storm_rs::MpqArchive::open(&built.out).unwrap();
    assert_eq!(named(&map.read_file(&format!("{at}.mdx")).unwrap()), format!("{skin}.tga"));
    assert_eq!(map.read_file(&format!("{skin}.tga")).unwrap(), tga);
    std::fs::remove_dir_all(kept().0).unwrap();
}

/// An asset's section changed: the map's data, and another's emitters
/// naming it, moved to its new reference; one new or there in both not.
#[test]
fn changed_assets_move_their_references() {
    let (m, t1, t2, e) = ("a".repeat(64), "b".repeat(64), "c".repeat(64), "d".repeat(64));
    let old = format!("[model]\nname=Knight\nhash={m}\ntextures={t1}\n\n[model]\nname=Aura\nhash={e}\n\n[model]\nname=Holder\nhash={e}\nemitters=X\n\n[model]\ningame=Units\\Human\\Footman\\Footman.mdx\ntextures={t1}\n");
    let knight = |t: &str| format!("[model]\nname=Knight\nhash={m}\ntextures={t}\n");
    let refs = |text: &str| parse(text).0.iter().map(Asset::reference).collect::<Vec<_>>();
    // Holder's emitters name Knight.
    let at = refs(&old)[0].clone();
    let old = old.replace("emitters=X", &format!("emitters={at}"));
    let before = refs(&old);
    let new = old.replacen(&knight(&t1), &knight(&t2), 1).replace(&format!("ingame=Units\\Human\\Footman\\Footman.mdx\ntextures={t1}"), &format!("ingame=Units\\Human\\Footman\\Footman.mdx\ntextures={t2}"));
    let (text, moves) = moved(&old, &new);
    let after = refs(&text);
    assert_eq!(moves.len(), 3, "{moves:?}");
    assert!(moves.contains(&(before[0].clone(), after[0].clone())) && moves.contains(&(before[2].clone(), after[2].clone())) && moves.contains(&(before[3].clone(), after[3].clone())));
    assert!(text.contains(&format!("emitters={}", after[0])), "{text}");
    // Aura unchanged, nothing moved for it; one added moves nothing.
    assert!(!moves.iter().any(|(a, _)| *a == before[1]));
    assert!(moved(&old, &format!("{old}\n[texture]\nhash={t2}\n")).1.is_empty());

    // In a binary file: as long, the rest as it was.
    let data = [b"\x00\x01".as_slice(), format!("{}.mdx\x00", before[0].to_ascii_uppercase().replace("BUNDLE:", "bundle:")).as_bytes(), b"\xff"].concat();
    let out = replace_references(&data, &moves.iter().cloned().collect()).unwrap();
    assert_eq!(out.len(), data.len());
    assert_eq!(out, [b"\x00\x01".as_slice(), format!("{}.mdx\x00", after[0]).as_bytes(), b"\xff"].concat());

    // On disk: the project's map files, assets.bni too.
    let tmp = crate::project::tests::TempDir::new("assets-moved");
    let root = tmp.0.clone();
    std::fs::create_dir_all(root.join("map")).unwrap();
    std::fs::write(root.join("map/assets.bni"), &old).unwrap();
    std::fs::write(root.join("map/war3map.w3u"), &data).unwrap();
    let project = crate::project::load(&root, "[map]\nroot=map\n").0;
    std::fs::write(root.join("map/assets.bni"), &new).unwrap();
    let files = move_references(&project, &moves).unwrap();
    assert_eq!(files.len(), 2, "{files:?}");
    assert_eq!(std::fs::read(root.join("map/war3map.w3u")).unwrap(), out);
    assert_eq!(std::fs::read_to_string(root.join("map/assets.bni")).unwrap(), text);
}
