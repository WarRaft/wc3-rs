use super::*;

/// Objects with no game: the ids stand for the fields' names, so a
/// table of a few of them.
fn game() -> Game {
    let slk = "ID;PWXL;N;E\nB;X4;Y4;D0\nC;X1;Y1;K\"ID\"\nC;X2;K\"field\"\nC;X3;K\"type\"\nC;X4;K\"displayName\"\n\
        C;X1;Y2;K\"uhpm\"\nC;X2;K\"HP\"\nC;X3;K\"int\"\nC;X4;K\"Hit Points\"\n\
        C;X1;Y3;K\"unam\"\nC;X2;K\"Name\"\nC;X3;K\"string\"\nC;X4;K\"Name\"\n\
        C;X1;Y4;K\"umvs\"\nC;X2;K\"spd\"\nC;X3;K\"int\"\nC;X4;K\"Speed\"\nE\n";
    let m = w3abdhqtu_rs::Metadata::load(Kind::Unit, |n| n.eq_ignore_ascii_case(Kind::Unit.metadata_file()).then(|| slk.to_string()));
    assert!(!m.is_empty());
    Game::default().with_metadata(Kind::Unit, m)
}

const TEXT: &str = "// the units of my map\n[w3u]\nversion=2\n\n// the hero\n[h000] // Alice\n_parent=hfoo\n// strong\nHP=500 // was 400\nName=\"Alice\"\n\n// the peasant\n[h001]\n_parent=hpea\nName=\"Bob\"\n";

fn changed(old: &str, f: impl FnOnce(&mut w3abdhqtu_rs::ObjectData)) -> String {
    let m = game();
    let mut data = w3abdhqtu_rs::parse(&to_bytes("war3map.w3u.bni", old.as_bytes(), &m).unwrap(), Kind::Unit).unwrap();
    f(&mut data);
    let bytes = data.to_bytes().unwrap();
    let text = updated("war3map.w3u.bni", old, &bytes, &m).unwrap();
    assert_eq!(to_bytes("war3map.w3u.bni", text.as_bytes(), &m).unwrap(), bytes, "{text}");
    text
}

#[test]
fn names_of_the_forms() {
    assert_eq!(binary_of("root/war3map.W3U.BNI"), Some("root/war3map.W3U"));
    assert_eq!((binary_of("wc3.bni"), binary_of("war3map.w3u"), binary_of("é.bni")), (None, None, None));
    assert_eq!(kind_of("war3map.w3a.bni"), Some(Kind::Ability));
}

#[test]
fn only_the_lines_that_change() {
    use w3abdhqtu_rs::Value;
    assert_eq!(changed(TEXT, |_| {}), TEXT);
    let one = changed(TEXT, |d| d.customs[0].sets[0].mods[0].value = Value::Int(650));
    assert_eq!(one, TEXT.replace("HP=500", "HP=650"));
    // Windows' line ends stay.
    let crlf = TEXT.replace('\n', "\r\n");
    assert_eq!(changed(&crlf, |d| d.customs[0].sets[0].mods[0].value = Value::Int(650)), one.replace('\n', "\r\n"));
    // One gone with its comment; one new at the end.
    let gone = changed(TEXT, |d| {
        d.customs.remove(0);
    });
    assert_eq!(gone, TEXT.replace(&TEXT[TEXT.find("// the hero").unwrap()..TEXT.find("// the peasant").unwrap()], ""));
    let new = changed(TEXT, |d| {
        let mut o = d.customs[1].clone();
        o.id = w3abdhqtu_rs::Rawcode::parse("h002").unwrap();
        d.customs.push(o);
    });
    assert!(new.starts_with(TEXT) && new.ends_with("\n\n[h002]\n_parent=hpea\nName=\"Bob\"\n"), "{new}");
    // A field gone, a field new.
    let field = changed(TEXT, |d| {
        let mods = &mut d.customs[0].sets[0].mods;
        let mut m = mods.remove(0);
        m.field = w3abdhqtu_rs::Rawcode::parse("umvs").unwrap();
        mods.push(m);
    });
    // The ids after the fields (`_tail`): a line of the object's.
    let foot = w3abdhqtu_rs::Rawcode::parse("hfoo").unwrap();
    let some = changed(TEXT, |d| d.customs[0].sets[0].mods[0].end = foot);
    assert_eq!(some, TEXT.replace("_parent=hfoo\n", "_parent=hfoo\n_tail=hfoo,HP\n"));
    let all = changed(&some, |d| d.customs[0].sets[0].mods[1].end = foot);
    assert_eq!(all, TEXT.replace("_parent=hfoo\n", "_parent=hfoo\n_tail=hfoo\n"));
    assert!(!field.contains("HP=500") && field.contains("// strong\nName=\"Alice\"\nspd=500\n"), "{field}");
}

#[test]
fn a_broken_text_is_kept() {
    let m = game();
    let bytes = to_bytes("war3map.w3u.bni", TEXT.as_bytes(), &m).unwrap();
    let broken = TEXT.replace("HP=500", "HP=many");
    let e = updated("war3map.w3u.bni", &broken, &bytes, &m).unwrap_err();
    assert!(e.starts_with("war3map.w3u.bni:9: ") && e.contains("mend it first"), "{e}");
}

#[test]
fn converted_there_and_back() {
    let dir = std::env::temp_dir().join(format!("wc3-text-form-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let m = game();
    let (bin, text) = (dir.join("war3map.w3u"), dir.join("war3map.w3u.bni"));
    let bytes = to_bytes("war3map.w3u", TEXT.as_bytes(), &m).unwrap();
    std::fs::write(&bin, &bytes).unwrap();
    let run = |p: &Path, t, r| convert(p, t, r, &m).unwrap();
    let done = run(&dir, true, false);
    assert!(done.len() == 1 && done[0].error.is_none() && !bin.exists() && text.exists(), "{:?}", done[0].error);
    let head = std::fs::read_to_string(&text).unwrap();
    assert!(head.starts_with("//") && head.lines().next().unwrap().ends_with("the build makes the binary."), "{head}");
    // Both there: neither touched, unless asked.
    std::fs::write(&bin, b"other").unwrap();
    let done = run(&text, false, false);
    assert!(done[0].both && std::fs::read(&bin).unwrap() == b"other" && text.exists());
    let done = run(&text, false, true);
    assert!(done[0].error.is_none() && std::fs::read(&bin).unwrap() == bytes && !text.exists());
    // One that doesn't read stays.
    std::fs::write(&bin, b"broken").unwrap();
    assert!(run(&dir, true, false)[0].error.is_some() && bin.exists() && !text.exists());
    assert!(attributes(&dir).unwrap() && !attributes(&dir).unwrap());
    std::fs::remove_dir_all(&dir).unwrap();
}

/// The formats that repeat their sections and keys.
fn small(name: &str, old: &str, new: &str) -> String {
    let g = Game::default();
    let bytes = to_bytes(name, new.as_bytes(), &g).unwrap();
    let text = updated(name, old, &bytes, &g).unwrap();
    assert_eq!(to_bytes(name, text.as_bytes(), &g).unwrap(), bytes, "{text}");
    text
}

#[test]
fn repeated_sections_keep_their_comments() {
    // The first of three alike goes: its comment with it, the others' stay.
    let old = "[w3i]\nversion=25\nname=\"Map\" // mine\n\n// red\n[player]\nnumber=0\nname=\"A\"\n\n// blue\n[player]\nnumber=1\nname=\"B\"\n\n// the rest\n[player]\nnumber=2\nname=\"C\"\n";
    let (red, blue) = (old.find("// red").unwrap(), old.find("// blue").unwrap());
    let gone = format!("{}{}", &old[..red], &old[blue..]);
    assert_eq!(small("war3map.w3i.bni", old, &gone), gone);
    // One changed among them; the fields left out (their defaults) stay so.
    let one = old.replace("name=\"B\"", "name=\"Bob\"");
    assert_eq!(small("war3map.w3i.bni", old, &one), one);
    // A default that changes comes in.
    let more = old.replace("number=1\n", "number=1\nstart_x=128\n");
    let text = small("war3map.w3i.bni", old, &more);
    assert!(text.contains("// blue\n[player]\nnumber=1\nstart_x=128\nname=\"B\"\n") || text.contains("// blue\n[player]\nnumber=1\nname=\"B\"\nstart_x=128\n"), "{text}");
    assert_eq!(text.lines().count(), old.lines().count() + 1, "{text}");
}

#[test]
fn a_region_renamed_moved_and_added() {
    let old = "[w3r]\nversion=5\n\n// where they come\n[Left]\nindex=0\nleft=-64.0 // west\n\n[Right]\nindex=1\n// east\nleft=64\n";
    let renamed = old.replace("[Left]", "[West]");
    assert_eq!(small("war3map.w3r.bni", old, &renamed), renamed);
    let moved = old.replace("-64.0", "-128");
    assert_eq!(small("war3map.w3r.bni", old, &moved), moved);
    // Put in another order: each with its comments.
    let turned = "[w3r]\nversion=5\n[Right]\nindex=1\nleft=64\n[Left]\nindex=0\nleft=-64\n";
    let text = small("war3map.w3r.bni", old, turned);
    assert!(text.find("[Right]") < text.find("// where they come\n[Left]") && text.contains("// west") && text.contains("// east"), "{text}");
    let added = format!("{old}\n[Mid]\nindex=2\nleft=1\n");
    assert!(small("war3map.w3r.bni", old, &added).starts_with(old));
}

#[test]
fn a_quote_in_a_value() {
    let old = "[w3i]\nversion=25\nname=\"The Map\\ // 1\" // its name\n";
    let new = old.replace("// 1", "// 2");
    assert_eq!(small("war3map.w3i.bni", old, &new), new);
}

#[test]
fn repeated_keys() {
    let old = "[imp]\nversion=1\n// icons\nfile=13,\"a.blp\"\nfile=13,\"b.blp\"\n// models\nfile=13,\"c.mdx\"\n";
    let new = old.replace("file=13,\"a.blp\"\n", "").replace("c.mdx\"\n", "c.mdx\"\nfile=13,\"d.mdx\"\n");
    assert_eq!(small("war3map.imp.bni", old, &new), new);
}

#[test]
fn an_ai_written_whole_keeps_the_authors() {
    let made = crate::ai::tests::TEXT;
    let old = made.replacen("[wai]\n", "// my AI\n[wai]\n", 1).replacen("race=2", "// orcs\nrace=2", 1);
    let new = made.replacen("race=2", "race=1", 1);
    assert_eq!(updated_ai(&old, &new), old.replacen("race=2", "race=1", 1));
    assert_eq!(updated_ai(&old, made), old);
}

fn doodads(n: usize) -> String {
    let mut out = "[doodads]\nversion=8\nsubversion=11\n".to_string();
    for i in 0..n {
        out += &format!("\n// tree {i}\n[doodad]\nid=LTlt\nx={}\ny=64 // row\nnumber={i}\n", i * 128);
    }
    out
}

/// Section `i` of [`doodads`], its comment with it.
fn tree(text: &str, i: usize) -> &str {
    let from = text.find(&format!("// tree {i}\n")).unwrap();
    text[from..].find("\n\n").map_or(&text[from..], |n| &text[from..from + n + 2])
}

/// Things placed are told by their numbers, however many there are.
#[test]
fn placed_things_keep_their_comments() {
    let old = doodads(6);
    // One goes at the start, one changes, one comes at the end.
    let new = old.replace(tree(&old, 1), "").replace("x=512", "x=500") + "\n[doodad]\nid=ATtr\nx=0\ny=0\nz=0\nnumber=9\n";
    let text = small("war3map.doo.bni", &old, &new);
    assert!(text.starts_with(&new[..new.find("\n[doodad]\nid=ATtr").unwrap()]), "{text}");
    // A number changed alone.
    let new = old.replace("number=3", "number=30");
    assert_eq!(small("war3map.doo.bni", &old, &new), new);
    // Many, with one number all (a protected map's).
    let old: String = doodads(4000).lines().map(|l| if l.starts_with("number=") { "number=0\n".to_string() } else { format!("{l}\n") }).collect();
    let new = old.replace(tree(&old, 10), "").replace(tree(&old, 3000), "").replace("x=192000\n", "x=1\n");
    let start = std::time::Instant::now();
    assert_eq!(small("war3map.doo.bni", &old, &new), new);
    eprintln!("4000 of one number: {:?}", start.elapsed());
}

/// `war3mapUnits.doo`'s text is a list of units, by the binary's name.
#[test]
fn units_by_their_files_name() {
    let old = "[units]\nversion=8\nsubversion=11\n\n// the hero\n[unit]\nid=Hpal\nx=1\ny=2\nplayer=1 // blue\nnumber=4\n";
    let new = old.replace("x=1", "x=64");
    assert_eq!(small("war3mapUnits.doo.bni", old, &new), new);
    assert!(to_bytes("war3map.doo.bni", old.as_bytes(), &Game::default()).is_err());
}

#[test]
fn the_same_ones_in_order_when_many() {
    let a: Vec<usize> = (0..3000).collect();
    let b: Vec<usize> = (0..3000).filter(|i| i % 700 != 5).collect();
    assert_eq!(in_order(a.len(), b.len(), |i, j| a[i] == b[j]).len(), b.len());
}

/// The terrain in two files: its header the text, its points beside it.
#[test]
fn a_terrain_in_two_files() {
    let dir = std::env::temp_dir().join(format!("wc3-text-form-terrain-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let g = Game::default();
    let (binary, text, half) = (dir.join("war3map.w3e"), dir.join("war3map.w3e.bni"), dir.join("war3map.w3e.bin"));
    let mut t = crate::terrain::tests::terrain();
    let bytes = t.to_bytes().unwrap();
    std::fs::write(&binary, &bytes).unwrap();
    // Points without their text aren't written over.
    std::fs::write(&half, b"mine").unwrap();
    assert!(convert(&dir, true, false, &g).unwrap()[0].error.as_ref().unwrap().contains("without their text"));
    std::fs::remove_file(&half).unwrap();
    assert!(convert(&dir, true, false, &g).unwrap()[0].error.is_none());
    assert!(!binary.exists() && half.exists());
    let read_back = || read(&binary, &g).unwrap();
    assert_eq!(read_back().unwrap(), bytes);
    // The editor's save: a point alone changes the points alone, in place.
    let kept = format!("// the ground\n{}", std::fs::read_to_string(&text).unwrap()).replace("tileset=L\n", "tileset=L // Lordaeron\n");
    std::fs::write(&text, &kept).unwrap();
    t.points[2].height += 5;
    save(&text, &t.to_bytes().unwrap(), &g).unwrap();
    assert_eq!((std::fs::read_to_string(&text).unwrap(), read_back().unwrap()), (kept.clone(), t.to_bytes().unwrap()));
    // A texture more, before the others.
    t.ground.insert(0, w3e_rs::Rawcode(*b"Ldro"));
    for p in &mut t.points {
        p.set_texture(w3e_rs::Version::of(11), 2);
    }
    save(&text, &t.to_bytes().unwrap(), &g).unwrap();
    let kept = kept.replace("Ldrt,Lgrs", "Ldro,Ldrt,Lgrs");
    assert_eq!((std::fs::read_to_string(&text).unwrap(), read_back().unwrap()), (kept.clone(), t.to_bytes().unwrap()));
    // The lists moved by hand: read so at once, the points written so when
    // it's settled.
    std::fs::write(&text, kept.replace("Ldro,Ldrt,Lgrs", "Lgrs,Ldrt")).unwrap();
    let was = std::fs::read(&half).unwrap();
    let now = w3e_rs::parse(&read_back().unwrap()).unwrap();
    assert!(now.points.iter().all(|p| p.texture(w3e_rs::Version::of(11)) == 0) && std::fs::read(&half).unwrap() == was);
    assert!(settle(&text).unwrap() && !settle(&text).unwrap() && std::fs::read(&half).unwrap() != was);
    assert_eq!(read_back().unwrap(), now.to_bytes().unwrap());
    // Back into the game's file: both halves away.
    assert!(convert(&dir, false, false, &g).unwrap().iter().all(|c| c.error.is_none()));
    assert!(!text.exists() && !half.exists() && std::fs::read(&binary).unwrap() == now.to_bytes().unwrap());
    std::fs::remove_dir_all(&dir).unwrap();
}
