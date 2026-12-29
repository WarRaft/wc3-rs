use super::*;

/// The problems of a script: names and types over the game's scripts, and
/// the rules of `strict`.
fn problems(text: &str, env: &jass_rs::names::Declarations) -> Vec<String> {
    let program = jass_rs::parse(text).unwrap_or_else(|e| panic!("line {}: {}", e.line, e.message));
    let mut out: Vec<String> = jass_rs::names::check(&program, &[env]).into_iter().map(|d| format!("{}: {}", d.rule, d.message)).collect();
    out.extend(
        jass_rs::lint(&program)
            .into_iter()
            .filter(|d| parser_rs::find_rule(d.rule).is_some_and(|r| r.groups.contains(&parser_rs::group::STRICT)) || d.rule == parser_rs::rule::DUPLICATE_DECLARATION)
            .map(|d| format!("{}: {}", d.rule, d.message)),
    );
    out
}

/// A real project built (`WC3_PROJECT`, a folder of one, `WC3_BUILD` its
/// build): its script has no problem the first root's `war3map.j` hasn't,
/// and every file of that map is in the map built, the same but for what
/// the build makes or leaves out.
#[test]
fn a_real_project_built() {
    let Some(dir) = std::env::var_os("WC3_PROJECT") else { return };
    let built = build_at(Path::new(&dir), std::env::var("WC3_BUILD").ok().as_deref()).unwrap_or_else(|e| panic!("{e:#?}"));
    println!("{built:#?}");
    let out = MpqArchive::open(&built.out).unwrap();
    let script = String::from_utf8_lossy(&out.read_file("war3map.j").unwrap()).into_owned();
    let manifest = crate::project::find_manifest(&Path::new(&dir).join(crate::project::MANIFEST)).unwrap();
    let (project, _) = crate::project::load(manifest.parent().unwrap(), &std::fs::read_to_string(&manifest).unwrap());
    let (game, _) = Lookup { game: project.game.clone(), roots: vec![], ..Default::default() }.open();
    let mut env = jass_rs::names::Declarations::default();
    for name in ["Scripts\\common.j", "Scripts\\Blizzard.j"] {
        let text = crate::document::decode(game.read(name).unwrap().0);
        env.extend(&jass_rs::names::Declarations::of(&jass_rs::parse(&text).unwrap()));
    }
    let ours = problems(&script, &env);
    let Some(base) = &built.base else { return };
    let base = MpqArchive::open(base).unwrap();
    let theirs = base.read_file("war3map.j").ok().map(|b| problems(&String::from_utf8_lossy(&b), &env)).unwrap_or_default();
    let only_ours: Vec<&String> = ours.iter().filter(|p| !theirs.contains(p)).collect();
    println!("problems: {} of ours, {} of the map's war3map.j", ours.len(), theirs.len());
    assert!(only_ours.is_empty(), "{:#?}", &only_ours[..only_ours.len().min(20)]);
    let mut same = 0;
    for name in base.list_files() {
        if left_out(&name) {
            continue;
        }
        assert_eq!(out.read_file(&name).ok(), base.read_file(&name).ok(), "{name}");
        same += 1;
    }
    println!("{same} files of the base alike");
}

/// A map's triggers taken out with their code (`EXTRACT_MAP`, the game in
/// `WC3_GAME`) into a project of its own (`EXTRACT_OUT`): it builds, and
/// with no problem; `a_real_project_built` on it compares the rest.
#[test]
fn triggers_taken_out_with_their_code_build() {
    let (Some(map), Some(out)) = (std::env::var_os("EXTRACT_MAP"), std::env::var_os("EXTRACT_OUT")) else { return };
    let (map, out) = (PathBuf::from(map), PathBuf::from(out));
    let game: Vec<PathBuf> = std::env::split_paths(&std::env::var_os("WC3_GAME").expect("WC3_GAME")).collect();
    let names = crate::names::names(&Lookup { game: game.clone(), roots: vec![], ..Default::default() });
    let wtg = crate::map::bytes(&map.join("war3map.wtg")).unwrap();
    let wtg_rs::File::Classic(f) = wtg_rs::parse_any(&wtg, &names.triggers).unwrap() else { panic!("1.31's layout") };
    let script = map.join("war3map.wct");
    let wct = crate::customtext::document(&script, &crate::map::bytes(&script).unwrap()).unwrap().text;
    let made = crate::triggers::extract_files(&f, Some(&wct)).unwrap();
    let _ = std::fs::remove_dir_all(&out);
    // The categories' folders, an empty one too (as Extract makes them).
    for folder in &made.folders {
        std::fs::create_dir_all(out.join("triggers").join(folder)).unwrap();
    }
    for (p, t) in &made.files {
        let path = out.join("triggers").join(p);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, t).unwrap();
    }
    let custom = made.files.iter().filter(|(p, _)| p.ends_with(".j")).count();
    std::fs::write(out.join("wc3.bni"), format!("[project]\ngame={:?}\n[code]\nsources=triggers/\n[map]\nroot={:?}\n[build]\n", game[0], map)).unwrap();
    let built = build_at(&out, None).unwrap_or_else(|e| panic!("{e:#?}"));
    println!("{} files of code ({custom} .j), {} triggers: {built:#?}", made.files.len(), f.triggers.len());
    // The map built opens with the triggers it runs: World Editor's files of
    // the .trg files, the map's own again (the categories numbered anew).
    // The custom script's text: its code the same (the line breaks of a
    // piece that mixes `\r\n` and `\n` aren't kept through its text, which
    // Extract cuts it from).
    let text = |b: &[u8]| wct_rs::text::to_text(&wct_rs::parse(b).unwrap(), wct_rs::text::Script::Jass).unwrap();
    let back_wct = crate::map::bytes(&built.out.join("war3map.wct")).expect("war3map.wct written");
    assert_eq!(text(&back_wct), text(&crate::map::bytes(&script).unwrap()), "war3map.wct");
    let back = wtg_rs::parse_any(&crate::map::bytes(&built.out.join("war3map.wtg")).expect("war3map.wtg written"), &names.triggers).unwrap();
    let wtg_rs::File::Classic(back) = back else { panic!("written as 1.31's") };
    let named = |f: &wtg_rs::Triggers| -> Vec<(String, String)> {
        f.triggers.iter().map(|t| (t.name.clone(), f.categories.iter().find(|c| c.index == t.category).map_or(String::new(), |c| c.name.clone()))).collect()
    };
    assert_eq!(named(&back), named(&f), "each trigger in its category");
    assert_eq!(back.variables, f.variables);
    let mut back = back;
    for (t, o) in back.triggers.iter_mut().zip(&f.triggers) {
        t.category = o.category;
    }
    assert_eq!(back.triggers, f.triggers);
}

/// A map's triggers taken out as JASS (`EXTRACT_JASS_MAP`, a map's folder,
/// the game in `WC3_GAME`) into a project of its own (`EXTRACT_JASS_OUT`):
/// its root the map's files but `war3map.wtg` and `war3map.wct`, as
/// Extract leaves them; it builds, with no error.
#[test]
fn triggers_taken_out_as_jass_build() {
    let (Some(map), Some(out)) = (std::env::var_os("EXTRACT_JASS_MAP"), std::env::var_os("EXTRACT_JASS_OUT")) else { return };
    let (map, out) = (PathBuf::from(map), PathBuf::from(out));
    let game: Vec<PathBuf> = std::env::split_paths(&std::env::var_os("WC3_GAME").expect("WC3_GAME")).collect();
    let names = crate::names::names(&Lookup { game: game.clone(), roots: vec![map.clone()], ..Default::default() });
    let wtg = crate::map::bytes(&map.join("war3map.wtg")).expect("wtg");
    let wtg_rs::File::Classic(f) = wtg_rs::parse_any(&wtg, &names.triggers).unwrap() else { panic!("1.31's layout") };
    let script = map.join("war3map.wct");
    let wct = crate::customtext::document(&script, &crate::map::bytes(&script).expect("wct bytes")).expect("wct text").text;
    let made = crate::triggers::extract_jass_files(&f, Some(&wct), &names.trigger_ui).unwrap();
    let _ = std::fs::remove_dir_all(&out);
    let root = out.join("root");
    for e in walk(&map) {
        let rel = e.strip_prefix(&map).unwrap();
        let name = rel.to_string_lossy().to_ascii_lowercase();
        if name == "war3map.wtg" || name == "war3map.wct" {
            continue;
        }
        std::fs::create_dir_all(root.join(rel).parent().expect("parent")).unwrap();
        std::fs::copy(&e, root.join(rel)).unwrap();
    }
    for folder in &made.folders {
        std::fs::create_dir_all(out.join("src").join(folder)).unwrap();
    }
    for (p, t) in &made.files {
        let path = out.join("src").join(p);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, t).unwrap();
    }
    std::fs::write(out.join("wc3.bni"), format!("[project]\ngame={:?}\n[code]\nsources=src\n[map]\nroot=root\n[build]\n", game[0])).unwrap();
    let built = build_at(&out, None).unwrap_or_else(|e| panic!("{e:#?}"));
    println!("{} files, {} triggers: {built:#?}", made.files.len(), f.triggers.len());
}

fn walk(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() { out.extend(walk(&p)) } else { out.push(p) }
    }
    out
}

/// The code of an extracted project's triggers put beside them, from the
/// map they came from (`CODE_MAP`) into the project's triggers' folder
/// (`CODE_DIR`, its `wc3.bni` above for the game): only `.j` files beside
/// `.trg` files there, none replaced. For projects extracted before
/// Extract took the code out too.
#[test]
fn code_put_beside_extracted_triggers() {
    let (Some(map), Some(dir)) = (std::env::var_os("CODE_MAP"), std::env::var_os("CODE_DIR")) else { return };
    let (map, dir) = (PathBuf::from(map), PathBuf::from(dir));
    let manifest = crate::project::find_manifest(&dir.join("x")).unwrap();
    let (project, _) = crate::project::load(manifest.parent().unwrap(), &std::fs::read_to_string(&manifest).unwrap());
    let names = crate::names::names(&Lookup { game: project.game.clone(), roots: vec![map.clone()], ..Default::default() });
    let wtg = crate::map::bytes(&map.join("war3map.wtg")).unwrap();
    let wtg_rs::File::Classic(f) = wtg_rs::parse_any(&wtg, &names.triggers).unwrap() else { panic!("1.31's layout") };
    let script = map.join("war3map.wct");
    let wct = crate::customtext::document(&script, &crate::map::bytes(&script).unwrap()).unwrap().text;
    let made = crate::triggers::extract_files(&f, Some(&wct)).unwrap();
    let (mut written, mut kept, mut missing) = (0, 0, Vec::new());
    for (p, t) in made.files.iter().filter(|(p, _)| p.ends_with(".j")) {
        let path = dir.join(p);
        let beside = path.with_extension("trg").is_file();
        if !beside {
            missing.push(p.clone());
        } else if path.exists() {
            kept += 1;
        } else {
            std::fs::write(&path, t).unwrap();
            written += 1;
        }
    }
    println!("{written} written, {kept} there already, no .trg for: {missing:?}");
    assert!(missing.is_empty());
}

#[test]
fn code_alone_builds_its_script_in_each_language() {
    let tmp = crate::project::tests::TempDir::new("code-alone");
    std::fs::create_dir_all(tmp.0.join("src")).unwrap();
    std::fs::write(tmp.0.join("src/main.j"), "native BJDebugMsg takes string s returns nothing\nfunction Half takes integer i returns integer\n    return i / 2\nendfunction\nfunction main takes nothing returns nothing\n    call BJDebugMsg(\"half: \" + I2S(Half(-7)))\nendfunction\nfunction config takes nothing returns nothing\nendfunction\nnative I2S takes integer i returns string\n").unwrap();
    std::fs::write(tmp.0.join("wc3.bni"), "[code]\nsources=src\n[build]\n[build]\nname=lua\nscript=lua\n").unwrap();
    // JASS: build/war3map.j.
    let j = build_at(&tmp.0, None).unwrap_or_else(|e| panic!("{e:#?}"));
    assert_eq!(j.out, tmp.0.join("build").join("war3map.j"));
    // What it made reads as strict JASS: no error of the build's own.
    assert!(j.errors.is_empty(), "{:?}", j.errors);
    let text = std::fs::read_to_string(&j.out).unwrap();
    assert!(text.contains("function main takes nothing returns nothing") && text.contains("function config"), "{text}");
    // Lua: build/war3map.lua, as Lua reads it.
    let l = build_at(&tmp.0, Some("lua")).unwrap_or_else(|e| panic!("{e:#?}"));
    assert_eq!(l.out, tmp.0.join("build").join("war3map.lua"));
    let text = std::fs::read_to_string(&l.out).unwrap();
    assert!(text.contains("function Half(i)\n    do return wcb__div(i, 2) end\nend"), "{text}");
    assert!(text.contains("BJDebugMsg(\"half: \" .. (I2S(Half(-7)) or \"\"))"), "{text}");
}

#[test]
fn jasshelpers_externals_run_on_the_map_built() {
    let tmp = crate::project::tests::TempDir::new("externals");
    let root = &tmp.0;
    std::fs::create_dir_all(root.join("map")).unwrap();
    std::fs::write(root.join("map/war3map.w3i"), w3i_rs::Info { version: 25, ..Default::default() }.to_bytes().unwrap()).unwrap();
    std::fs::create_dir_all(root.join("src")).unwrap();
    // A tool: what it's given, and its input, into a file beside the project.
    std::fs::create_dir_all(root.join("tools")).unwrap();
    std::fs::write(root.join("tools/tool.sh"), "printf '%s|' \"$@\" > \"$(dirname \"$0\")/args.txt\"\ncat > \"$(dirname \"$0\")/input.txt\"\ncase \"$3\" in fail) echo broke >&2; exit 3;; esac\n[ -f \"$4\" ] && cp \"$4\" \"$(dirname \"$0\")/file.txt\"\necho done\n").unwrap();
    let code = |text: &str| std::fs::write(root.join("src/main.j"), format!("// vJASS\n{text}\nfunction main takes nothing returns nothing\nendfunction\nfunction config takes nothing returns nothing\nendfunction\n")).unwrap();
    std::fs::write(root.join("wc3.bni"), "[map]\nroot=map\n[code]\nsources=src\n[build]\n[external]\nTOOL=\"/bin/sh\",\"tools/tool.sh\"\n").unwrap();
    let read = |f: &str| std::fs::read_to_string(root.join("tools").join(f)).unwrap_or_default();

    // A block: its lines the tool's input; the map's path, the lookup paths, then its own arguments.
    code("//! externalblock TOOL w3u \"two words\"\n//! i first\n//! i\n//! endexternalblock");
    let b = build_at(root, None).unwrap_or_else(|e| panic!("{e:#?}"));
    let args: Vec<String> = read("args.txt").trim_end_matches('|').split('|').map(String::from).collect();
    assert_eq!(args[0], b.out.to_string_lossy());
    assert!(args[1].split(';').next().is_some_and(|p| p == root.to_string_lossy().replace('\\', "/")), "{args:?}");
    assert_eq!(&args[2..], ["w3u", "two words"]);
    assert_eq!(read("input.txt"), "first\n\n");
    assert!(b.notes.iter().any(|n| n.ends_with("`//! external TOOL` ran: done")), "{:?}", b.notes);

    // `$FILENAME$`: the block in a file (its extension), no input.
    code("//! externalblock extension=lua TOOL x $FILENAME$\n//! i print(1)\n//! endexternalblock");
    build_at(root, None).unwrap_or_else(|e| panic!("{e:#?}"));
    assert_eq!(read("file.txt"), "print(1)\n");
    assert!(read("args.txt").contains(".lua|"), "{}", read("args.txt"));

    // A tool that fails, or isn't named: the build's error, at its line.
    code("//! external TOOL fail");
    let e = build_at(root, None).unwrap_err();
    assert!(e[0].ends_with("main.j:2: `//! external TOOL` failed (3): broke"), "{e:?}");
    code("//! external Other");
    let e = build_at(root, None).unwrap_err();
    assert!(e[0].ends_with("main.j:2: `//! external Other`: wc3.bni has no [external] Other= (the tool's program)"), "{e:?}");
}

#[test]
fn a_base_maps_copy_is_compacted() {
    let tmp = crate::project::tests::TempDir::new("compact");
    let root = &tmp.0;
    // The base: a big script the build replaces.
    let mut x: u32 = 7;
    let noise: Vec<u8> = (0..300_000).map(|_| { x ^= x << 13; x ^= x >> 17; x ^= x << 5; b'a' + (x % 26) as u8 }).collect();
    let old = [b"// old\n".to_vec(), noise].concat();
    let info = w3i_rs::Info { version: 25, ..Default::default() }.to_bytes().unwrap();
    crate::map::tests::make_map_bytes(&root.join("base.w3x"), &[("war3map.w3i", info), ("war3map.j", old)]);
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::write(root.join("src/main.j"), "function main takes nothing returns nothing\nendfunction\nfunction config takes nothing returns nothing\nendfunction\n").unwrap();
    std::fs::write(root.join("wc3.bni"), "[map]\nroot=base.w3x\n[code]\nsources=src\n[build]\n").unwrap();
    let b = build_at(root, None).unwrap_or_else(|e| panic!("{e:#?}"));
    assert_eq!(b.base.as_deref(), Some(root.join("base.w3x").as_path()));
    assert!(!b.notes.iter().any(|n| n.contains("isn't compacted")), "{:?}", b.notes);
    // The old script's space given back: smaller than the base.
    let (base, out) = (std::fs::metadata(root.join("base.w3x")).unwrap().len(), std::fs::metadata(&b.out).unwrap().len());
    assert!(out < base, "{base} -> {out}");
    let a = storm_rs::archive::MpqArchive::open(&b.out).unwrap();
    assert!(String::from_utf8(a.read_file("war3map.j").unwrap()).unwrap().contains("function main takes nothing returns nothing"));
}

#[test]
fn a_protected_maps_own_script_is_kept() {
    let tmp = crate::project::tests::TempDir::new("protected");
    let root = &tmp.0;
    // A protected map: no triggers, its script in Scripts\war3map.j.
    let info = w3i_rs::Info { version: 25, ..Default::default() }.to_bytes().unwrap();
    let script = b"function main takes nothing returns nothing\n    call TheRealCode()\nendfunction\n".to_vec();
    crate::map::tests::make_map_bytes(&root.join("base.w3x"), &[("war3map.w3i", info), ("Scripts\\war3map.j", script.clone())]);
    std::fs::write(root.join("wc3.bni"), "[map]\nroot=base.w3x\n[build]\n").unwrap();
    let b = build_at(root, None).unwrap_or_else(|e| panic!("{e:#?}"));
    assert_eq!((b.script.as_str(), b.triggers.as_str()), ("Scripts\\war3map.j", "none"));
    assert!(b.notes.iter().any(|n| n.contains("its own script (Scripts\\war3map.j) is kept as it is")), "{:?}", b.notes);
    let a = storm_rs::archive::MpqArchive::open(&b.out).unwrap();
    assert_eq!(a.read_file("Scripts\\war3map.j").unwrap(), script);
    // None made in front of it: the game would run that one.
    assert!(a.read_file("war3map.j").is_err());
}

/// A build's script goes through strict JASS: what the game wouldn't
/// read is the build's error, said with its line.
#[test]
fn a_built_script_is_checked_as_strict_jass() {
    let common = "type unit extends handle\nnative KillUnit takes unit u returns nothing\n";
    let read = |n: &str| (n == "Scripts\\common.j").then(|| common.as_bytes().to_vec());
    assert!(strict_check("function main takes nothing returns nothing\n    call KillUnit(null)\nendfunction\n", &read, &Default::default()).is_empty());
    let bad = |script: &str| strict_check(script, &read, &Default::default());
    // jass-vm left in it, a rule of `strict`, an unknown name.
    assert!(bad("function main takes nothing returns boolean\n    return !true\nendfunction\n")[0].starts_with("war3map.j:2: "));
    assert!(bad("function main takes nothing returns nothing\n    KillUnit(null)\nendfunction\n")[0].contains("strict JASS"));
    assert_eq!(bad("function main takes nothing returns nothing\n    call Missing()\nendfunction\n").len(), 1);
}

/// Code kept in a root (a hero's model, textures and code side by side)
/// is a source: the script is made of it, the map doesn't hold it. What
/// the game reads from a map as it is stays: `.ai`, `.pld`, the map's
/// own `Scripts\Blizzard.j`. A root's `war3map.j` is an earlier build's,
/// not code, even among the sources.
#[test]
fn code_in_a_root_is_a_source_not_a_file_of_the_map() {
    let tmp = crate::project::tests::TempDir::new("root-code");
    let root = &tmp.0;
    let hero = root.join("map/DemonHunter");
    std::fs::create_dir_all(hero.join("../Scripts")).unwrap();
    std::fs::create_dir_all(&hero).unwrap();
    std::fs::write(root.join("map/war3map.w3i"), w3i_rs::Info { version: 25, ..Default::default() }.to_bytes().unwrap()).unwrap();
    std::fs::write(hero.join("DemonHunter.mdx"), b"MDLX").unwrap();
    std::fs::write(hero.join("Hero.j"), "function HeroInit takes nothing returns nothing\nendfunction\n").unwrap();
    std::fs::write(hero.join("hero.lua"), "-- nothing").unwrap();
    std::fs::write(hero.join("elf.ai"), "function main takes nothing returns nothing\nendfunction\n").unwrap();
    std::fs::write(hero.join("load.pld"), "function PreloadFiles takes nothing returns nothing\nendfunction\n").unwrap();
    std::fs::write(root.join("map/Scripts/Blizzard.j"), "function BJ takes nothing returns nothing\nendfunction\n").unwrap();
    std::fs::write(root.join("map/war3map.j"), "function main takes nothing returns nothing\n    call Old()\nendfunction\n").unwrap();
    std::fs::write(root.join("wc3.bni"), "[map]\nroot=map\n[code]\nsources=map\n[build]\n").unwrap();
    let b = build_at(root, None).unwrap_or_else(|e| panic!("{e:#?}"));
    let a = storm_rs::archive::MpqArchive::open(&b.out).unwrap();
    let mut names: Vec<String> = a.list_files().into_iter().filter(|n| !n.starts_with('(')).collect();
    names.sort();
    assert_eq!(names, ["DemonHunter\\DemonHunter.mdx", "DemonHunter\\elf.ai", "DemonHunter\\load.pld", "Scripts\\Blizzard.j", "war3map.j", "war3map.w3i"], "{names:?}");
    let script = String::from_utf8(a.read_file("war3map.j").unwrap()).unwrap();
    // The hero's code is in the script; the old war3map.j isn't code.
    assert!(script.contains("function HeroInit") && !script.contains("Old()"), "{script}");
}

/// cJass on (`[cjass] enable=1`): what its preprocessor makes is built, an
/// included file put in its place once (not built alone too).
#[test]
fn cjass_code_is_built_as_its_preprocessor_makes_it() {
    let tmp = crate::project::tests::TempDir::new("build-cjass");
    let root = &tmp.0;
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::write(root.join("wc3.bni"), "[code]\nsources=src\n[cjass]\nenable=1\n[build]\n").unwrap();
    std::fs::write(root.join("src/main.j"), "include \"lib.j\"\ndefine SECONDS = 2.5\nfunction main takes nothing returns nothing\n    call Wait(SECONDS)\nendfunction\nfunction config takes nothing returns nothing\nendfunction\n").unwrap();
    std::fs::write(root.join("src/lib.j"), "#guard lib_j\nfunction Wait takes real s returns nothing\nendfunction\n").unwrap();
    let b = build_at(root, None).unwrap_or_else(|e| panic!("{e:#?}"));
    let script = std::fs::read_to_string(&b.out).unwrap();
    assert_eq!(script.matches("function Wait takes real s returns nothing").count(), 1, "{script}");
    assert!(script.contains("call Wait(2.5)"), "{script}");
}

/// cJass's syntax (its manual's examples): built into the game's JASS,
/// which reads as strict JASS with no problem of the build's own.
#[test]
fn cjass_syntax_is_built_into_jass() {
    let tmp = crate::project::tests::TempDir::new("build-cjass-syntax");
    let root = &tmp.0;
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::write(root.join("wc3.bni"), "[code]\nsources=src\n[cjass]\nenable=1\n[build]\n").unwrap();
    std::fs::write(
        root.join("src/main.j"),
        "native BJDebugMsg takes string s returns nothing\nnative I2S takes integer i returns string\n\
integer pow(integer num, integer p) {\n    integer res = 1, i = 0\n    whilenot (i++ >= p) {\n        res *= num\n    }\n    do {\n        res -= 1\n    } whilenot (i-- <= 0)\n    return res\n}\n\
nothing show(integer x) {\n    if (x > 3) {\n        BJDebugMsg(I2S(--x))\n    } else {\n        BJDebugMsg(\"small\"); BJDebugMsg(I2S(x))\n    }\n}\n\
nothing main() {\n    show(pow(2, 5))\n}\nnothing config() {}\n",
    )
    .unwrap();
    let b = build_at(root, None).unwrap_or_else(|e| panic!("{e:#?}"));
    assert!(b.errors.is_empty(), "{:?}", b.errors);
    let script = std::fs::read_to_string(&b.out).unwrap();
    assert!(script.contains("function pow takes integer num,integer p returns integer") || script.contains("function pow takes integer num, integer p returns integer"), "{script}");
    assert!(script.contains("exitwhen"), "{script}");
}

/// jass-vm's overloads: each named apart for the game, each call the
/// overload its arguments fit; strict JASS with no problem of its own.
#[test]
fn overloads_are_built_apart() {
    let tmp = crate::project::tests::TempDir::new("build-overloads");
    let root = &tmp.0;
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::write(root.join("wc3.bni"), "[code]\nsources=src\n[build]\n").unwrap();
    std::fs::write(
        root.join("src/main.j"),
        "native I2S takes integer i returns string\nfunction Log takes string s returns nothing\nendfunction\nfunction Log takes integer i returns nothing\n    call Log(I2S(i))\nendfunction\nfunction main takes nothing returns nothing\n    call Log(\"a\")\n    call Log(2)\nendfunction\nfunction config takes nothing returns nothing\nendfunction\n",
    )
    .unwrap();
    let b = build_at(root, None).unwrap_or_else(|e| panic!("{e:#?}"));
    assert!(b.errors.is_empty(), "{:?}", b.errors);
    let script = std::fs::read_to_string(&b.out).unwrap();
    assert!(script.contains("function Log__string takes string s returns nothing"), "{script}");
    assert!(script.contains("call Log__string(I2S(i))") && script.contains("call Log__string(\"a\")") && script.contains("call Log__integer(2)"), "{script}");
}

/// cJass's library (no such files in the project): AdicHelper's own files,
/// `cj_print.j`'s formats and a user's kind, built into strict JASS with no
/// problem of its own.
#[test]
fn cjass_standard_library_built() {
    let tmp = crate::project::tests::TempDir::new("build-cjass-lib");
    let root = &tmp.0;
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::write(root.join("wc3.bni"), "[code]\nsources=src\n[cjass]\nenable=1\n[build]\n").unwrap();
    let natives = "type player extends handle\nnative I2S takes integer i returns string\nnative Player takes integer n returns player\nnative GetPlayerId takes player p returns integer\nnative GetLocalPlayer takes nothing returns player\nnative DisplayTimedTextToPlayer takes player p, real x, real y, real t, string s returns nothing\nnative GetPlayerName takes player p returns string\nnative ExecuteFunc takes string f returns nothing\n";
    std::fs::write(
        root.join("src/main.j"),
        format!("{natives}include \"cj_types.j\"\ninclude \"cj_order.j\"\ninclude \"cj_print.j\"\nsetdef cj_sprintf_argTyp_User = \"^n^=<GetPlayerName(Player($))>\"\nvoid main() {{\n    int o = order_smart\n    printf(\"order %i, %b, %n\", o, true, 0)\n}}\nvoid config() {{\n}}\n"),
    )
    .unwrap();
    let b = build_at(root, None).unwrap_or_else(|e| panic!("{e:#?}"));
    assert!(b.errors.is_empty(), "{:?}", b.errors);
    let script = std::fs::read_to_string(&b.out).unwrap();
    assert!(script.contains("851971") && script.contains("call DisplayTimedTextToPlayer(GetLocalPlayer(), 0., 0., 60., \"order \" + I2S(o) + \", \" + cj_sprintf_b2s(true) + \", \" + GetPlayerName(Player(0)))"), "{script}");
}

/// A protected map with its `war3map.wct` left and no `war3map.wtg`: the
/// custom script can't be told whose, what's left of the triggers taken
/// out; the map's own script is kept, as with none.
#[test]
fn a_protected_maps_custom_script_left_is_not_built() {
    let tmp = crate::project::tests::TempDir::new("protected-wct");
    let root = &tmp.0;
    let info = w3i_rs::Info { version: 25, ..Default::default() }.to_bytes().unwrap();
    let script = b"function main takes nothing returns nothing\n    call TheRealCode()\nendfunction\n".to_vec();
    let wct = wct_rs::CustomText { header: wct_rs::Code::new(b"function SaveLoad takes nothing returns nothing\r\n    set udg_Gone = 1\r\nendfunction\r\n"), ..wct_rs::CustomText::default() };
    crate::map::tests::make_map_bytes(&root.join("base.w3x"), &[("war3map.w3i", info), ("war3map.j", script.clone()), ("war3map.wct", wct.to_bytes().unwrap())]);
    std::fs::write(root.join("wc3.bni"), "[map]\nroot=base.w3x\n[build]\n").unwrap();
    let b = build_at(root, None).unwrap_or_else(|e| panic!("{e:#?}"));
    assert!(b.errors.is_empty(), "{:?}", b.errors);
    assert!(b.notes.iter().any(|n| n.contains("its own script (war3map.j) is kept as it is")), "{:?}", b.notes);
    let a = storm_rs::archive::MpqArchive::open(&b.out).unwrap();
    assert_eq!(a.read_file("war3map.j").unwrap(), script);
}

/// A Lua map with no triggers (a protected one): its `war3map.lua` kept,
/// no `war3map.j` made beside it.
#[test]
fn a_protected_lua_maps_own_script_is_kept() {
    let tmp = crate::project::tests::TempDir::new("protected-lua");
    let root = &tmp.0;
    let info = w3i_rs::Info { version: 28, script: 1, ..Default::default() }.to_bytes().unwrap();
    let script = b"function main()\n    TheRealCode()\nend\n".to_vec();
    crate::map::tests::make_map_bytes(&root.join("base.w3x"), &[("war3map.w3i", info), ("war3map.lua", script.clone())]);
    std::fs::write(root.join("wc3.bni"), "[map]\nroot=base.w3x\n[build]\n").unwrap();
    let b = build_at(root, None).unwrap_or_else(|e| panic!("{e:#?}"));
    assert!(b.notes.iter().any(|n| n.contains("its own script (war3map.lua) is kept as it is")), "{:?}", b.notes);
    let a = storm_rs::archive::MpqArchive::open(&b.out).unwrap();
    assert_eq!(a.read_file("war3map.lua").unwrap(), script);
    assert!(a.read_file("war3map.j").is_err());
}

/// Icons of the project's sources: the ones the map names made into it
/// with the disabled button the game asks for by itself; the sources
/// never, even in a root.
#[test]
fn the_icons_the_map_names_are_made_into_it_and_their_sources_left_out() {
    let tmp = crate::project::tests::TempDir::new("icons");
    let root = &tmp.0;
    std::fs::create_dir_all(root.join("map/icons/sets/mine")).unwrap();
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::write(root.join("map/war3map.w3i"), w3i_rs::Info { version: 25, ..Default::default() }.to_bytes().unwrap()).unwrap();
    let png = |c: [u8; 4]| {
        
        crate::texture::convert("x.tga", &[[0u8, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 8, 0, 8, 0, 32, 0x28].as_slice(), &[c[2], c[1], c[0], c[3]].repeat(64)].concat(), crate::texture::Target::Png).unwrap()
    };
    std::fs::write(root.join("map/icons/Fire.png"), png([255, 0, 0, 255])).unwrap();
    std::fs::write(root.join("map/icons/Ice.png"), png([0, 0, 255, 255])).unwrap();
    // A set of the project's: its folder isn't an icon.
    std::fs::write(root.join("map/icons/sets/mine/set.bni"), "[set]\nname=mine\n[X]\npath=X%name%.tga\nfit=4\n").unwrap();
    std::fs::write(root.join("map/icons/sets/mine/frame.png"), png([0, 0, 0, 255])).unwrap();
    // Named by the code, as JASS writes a string, without its extension.
    std::fs::write(root.join("src/main.j"), "function main takes nothing returns nothing\n    local string s = \"ReplaceableTextures\\\\CommandButtons\\\\BTNFire\"\nendfunction\nfunction config takes nothing returns nothing\nendfunction\n").unwrap();
    std::fs::write(root.join("wc3.bni"), "[map]\nroot=map\n[code]\nsources=src\n[icons]\nsource=map/icons\n[build]\n").unwrap();
    let b = build_at(root, None).unwrap_or_else(|e| panic!("{e:#?}"));
    let a = storm_rs::archive::MpqArchive::open(&b.out).unwrap();
    let mut names: Vec<String> = a.list_files().into_iter().filter(|n| !n.starts_with('(')).collect();
    names.sort();
    assert_eq!(names, ["ReplaceableTextures\\CommandButtonsDisabled\\DISBTNFire.blp", "ReplaceableTextures\\CommandButtons\\BTNFire.blp", "war3map.j", "war3map.w3i"]);
    assert!(b.notes.iter().any(|n| n == "2 icons made of their sources"), "{:?}", b.notes);
    let btn = crate::texture::decode(&a.read_file("ReplaceableTextures\\CommandButtons\\BTNFire.blp").unwrap());
    assert_eq!((btn.width, btn.height), (64, 64));
    // Kept made, out of the repository.
    assert_eq!(std::fs::read_to_string(root.join(".wc3/.gitignore")).unwrap(), "*\n");
    assert_eq!(std::fs::read_dir(root.join(".wc3/icons")).unwrap().count(), 2);
    // A root's own file of the name wins.
    std::fs::create_dir_all(root.join("map/ReplaceableTextures/CommandButtons")).unwrap();
    std::fs::write(root.join("map/ReplaceableTextures/CommandButtons/BTNFire.blp"), b"mine").unwrap();
    let b = build_at(root, None).unwrap();
    let a = storm_rs::archive::MpqArchive::open(&b.out).unwrap();
    assert_eq!(a.read_file("ReplaceableTextures\\CommandButtons\\BTNFire.blp").unwrap(), b"mine");
    assert!(a.read_file("ReplaceableTextures\\CommandButtonsDisabled\\DISBTNFire.blp").is_ok());
}

#[test]
fn vm_built_into_the_map_as_war3map_bni() {
    let tmp = crate::project::tests::TempDir::new("war3map-bni");
    let root = &tmp.0;
    let info = w3i_rs::Info { version: 25, ..Default::default() }.to_bytes().unwrap();
    crate::map::tests::make_map_bytes(&root.join("base.w3x"), &[("war3map.w3i", info)]);
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::write(root.join("src/main.j"), "function main takes nothing returns nothing\nendfunction\nfunction config takes nothing returns nothing\nendfunction\n").unwrap();
    let manifest = "[map]\nroot=base.w3x\n[code]\nsources=src\n[build]\n";
    // Nothing set: no file.
    std::fs::write(root.join("wc3.bni"), manifest).unwrap();
    let b = build_at(root, None).unwrap_or_else(|e| panic!("{e:#?}"));
    assert!(!storm_rs::archive::MpqArchive::open(&b.out).unwrap().has_file("war3map.bni"));
    std::fs::write(root.join("wc3.bni"), format!("{manifest}vm=0\n")).unwrap();
    let b = build_at(root, None).unwrap_or_else(|e| panic!("{e:#?}"));
    let text = String::from_utf8(storm_rs::archive::MpqArchive::open(&b.out).unwrap().read_file("war3map.bni").unwrap()).unwrap();
    assert!(text.ends_with("[jass]\nvm=0\n"), "{text}");
    // As the game reads it (wc3-run reads it so).
    let t = bni_rs::game::read(text.as_bytes());
    assert_eq!(t.get("jass", "vm", 0), Some("0"));
    // The loading screen not waiting for a key.
    std::fs::write(root.join("wc3.bni"), format!("{manifest}press_key=0\n")).unwrap();
    let b = build_at(root, None).unwrap_or_else(|e| panic!("{e:#?}"));
    let text = String::from_utf8(storm_rs::archive::MpqArchive::open(&b.out).unwrap().read_file("war3map.bni").unwrap()).unwrap();
    let t = bni_rs::game::read(text.as_bytes());
    assert_eq!((t.get("loading", "press_key", 0), t.get("jass", "vm", 0)), (Some("0"), None), "{text}");
    // Drawing is the player's: [graphics] no setting of the project.
    let (_, issues) = crate::project::load(root, "[graphics]\nshadows=1\n");
    assert!(issues.iter().any(|i| i.message.starts_with("unknown section [graphics]")), "{issues:?}");
}

#[test]
fn jass_vm_builds_the_program_for_wc3_runs_vm() {
    let tmp = crate::project::tests::TempDir::new("jassvm");
    let root = &tmp.0;
    let info = w3i_rs::Info { version: 25, ..Default::default() }.to_bytes().unwrap();
    // The game's scripts, as the lookup finds them (here: in the map):
    // what the map's `main` and `config` call.
    let common = b"type agent extends handle
type trigger extends agent
type event extends agent
type unit extends agent
type group extends agent
type itemtype extends handle
type mapcontrol extends handle
type placement extends handle
type camerafield extends handle
type cameramargin extends handle
globals
    constant placement MAP_PLACEMENT_TEAMS_TOGETHER = ConvertPlacement(0)
    constant placement MAP_PLACEMENT_USE_MAP_SETTINGS = ConvertPlacement(0)
    constant integer CAMERA_MARGIN_LEFT = 0
    constant integer CAMERA_MARGIN_RIGHT = 1
    constant integer CAMERA_MARGIN_TOP = 2
    constant integer CAMERA_MARGIN_BOTTOM = 3
endglobals
native ConvertPlacement takes integer i returns placement
native ConvertItemType takes integer i returns itemtype
native I2S takes integer i returns string
native SetMapName takes string name returns nothing
native SetMapDescription takes string description returns nothing
native SetPlayers takes integer playercount returns nothing
native SetTeams takes integer teamcount returns nothing
native SetGamePlacement takes placement placementType returns nothing
native GetCameraMargin takes integer whichMargin returns real
native SetCameraBounds takes real x1, real y1, real x2, real y2, real x3, real y3, real x4, real y4 returns nothing
native SetMapMusic takes string musicName, boolean random, integer index returns nothing
"
    .to_vec();
    let blizzard = b"globals
    integer bj_x = 1
endglobals
function BJDebugMsg takes string s returns nothing
endfunction
function InitGenericPlayerSlots takes nothing returns nothing
endfunction
function InitBlizzard takes nothing returns nothing
endfunction
"
    .to_vec();
    crate::map::tests::make_map_bytes(&root.join("base.w3x"), &[("war3map.w3i", info), ("Scripts\\common.j", common), ("Scripts\\Blizzard.j", blizzard)]);
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::write(
        root.join("src/main.j"),
        "struct P\n    integer v = 2\nendstruct\nfunction main takes nothing returns nothing\n    local P p = P.create()\n    call BJDebugMsg(I2S(p.v + bj_x))\nendfunction\nfunction config takes nothing returns nothing\nendfunction\n",
    )
    .unwrap();
    let manifest = "[map]\nroot=base.w3x\n[code]\nsources=src\n[build]\n";
    // script=j (the default): war3map.j alone, whatever vm says.
    for vm in ["", "vm=1\n", "vm=0\n"] {
        std::fs::write(root.join("wc3.bni"), format!("{manifest}{vm}")).unwrap();
        let b = build_at(root, None).unwrap_or_else(|e| panic!("{e:#?}"));
        let a = storm_rs::archive::MpqArchive::open(&b.out).unwrap();
        assert!(!a.has_file(wc3_build::bytecode::FILE), "{vm}");
        assert!(String::from_utf8(a.read_file("war3map.j").unwrap()).unwrap().contains("function main takes nothing returns nothing"));
    }
    // script=jvm: war3map.jvm alone, the game's script its declarations.
    std::fs::write(root.join("wc3.bni"), format!("{manifest}script=jvm\n")).unwrap();
    let b = build_at(root, None).unwrap_or_else(|e| panic!("{e:#?}"));
    assert!(b.errors.is_empty(), "{:?}", b.errors);
    let a = storm_rs::archive::MpqArchive::open(&b.out).unwrap();
    assert!(!a.has_file("war3map.j"));
    // Its declarations at its end (the game's script): no bodies.
    let p = a.read_file(wc3_build::bytecode::FILE).unwrap();
    let text = String::from_utf8_lossy(&p);
    assert!(p.starts_with(b"JVM\0") && text.contains("function main takes nothing returns nothing") && !text.contains("BJDebugMsg(I2S"), "{text}");
    // jvm's natives declared by none: its declarations put first, used ones
    // among the game's (its types: the game declares them before them).
    std::fs::write(root.join("src/ui.j"), "function UI takes nothing returns nothing\n    call BlzEnableCursor(true)\n    call BlzFrameSetVisible(BlzGetOriginFrame(ORIGIN_FRAME_PORTRAIT, 0), false)\nendfunction\n").unwrap();
    let b = build_at(root, None).unwrap_or_else(|e| panic!("{e:#?}"));
    assert!(b.errors.is_empty(), "{:?}", b.errors);
    let p = storm_rs::archive::MpqArchive::open(&b.out).unwrap().read_file(wc3_build::bytecode::FILE).unwrap();
    let text = String::from_utf8_lossy(&p);
    assert!(text.contains("type framehandle extends") && text.contains("native BlzEnableCursor"), "{text}");
    // Not for the game's JASS: its natives are the game's alone.
    std::fs::write(root.join("wc3.bni"), format!("{manifest}script=j\n")).unwrap();
    assert!(build_at(root, None).map_or(true, |b| !b.errors.is_empty()));
    std::fs::remove_file(root.join("src/ui.j")).unwrap();
    // Not with the game's VM asked for.
    std::fs::write(root.join("wc3.bni"), format!("{manifest}script=jvm\nvm=0\n")).unwrap();
    assert!(build_at(root, None).is_err());
    // A program that can't be made: an error.
    std::fs::write(root.join("src/main.j"), "function main takes nothing returns nothing\n    call Nope()\nendfunction\nfunction config takes nothing returns nothing\nendfunction\nfunction Nope takes nothing returns nothing\n    call UnknownNative()\nendfunction\n").unwrap();
    std::fs::write(root.join("wc3.bni"), format!("{manifest}script=jvm\n")).unwrap();
    match build_at(root, None) {
        Ok(b) => assert!(!b.errors.is_empty() && !storm_rs::archive::MpqArchive::open(&b.out).unwrap().has_file(wc3_build::bytecode::FILE)),
        Err(e) => assert!(!e.is_empty()),
    }
}

/// A map's own script kept as it is (no triggers, no code), script=jvm:
/// its program alone, made of it as the game reads it.
#[test]
fn a_kept_scripts_program() {
    let tmp = crate::project::tests::TempDir::new("jassvmkept");
    let root = &tmp.0;
    let info = w3i_rs::Info { version: 25, ..Default::default() }.to_bytes().unwrap();
    let common = b"native I2S takes integer i returns string\n".to_vec();
    let blizzard = b"function BJDebugMsg takes string s returns nothing\nendfunction\nfunction Unused takes nothing returns nothing\nendfunction\n".to_vec();
    let script = b"function main takes nothing returns nothing\n    call BJDebugMsg(I2S(1))\nendfunction\nfunction config takes nothing returns nothing\nendfunction\n".to_vec();
    crate::map::tests::make_map_bytes(&root.join("base.w3x"), &[("war3map.w3i", info), ("Scripts\\common.j", common), ("Scripts\\Blizzard.j", blizzard), ("war3map.j", script)]);
    std::fs::write(root.join("wc3.bni"), "[map]\nroot=base.w3x\n[build]\nscript=jvm\n").unwrap();
    let b = build_at(root, None).unwrap_or_else(|e| panic!("{e:#?}"));
    assert!(b.errors.is_empty(), "{:?}", b.errors);
    let a = storm_rs::archive::MpqArchive::open(&b.out).unwrap();
    assert!(!a.has_file("war3map.j"));
    // Its names in it: Blizzard.j's the script uses, not the rest.
    let p = a.read_file(wc3_build::bytecode::FILE).unwrap();
    let has = |n: &[u8]| p.windows(n.len()).any(|w| w == n);
    assert!(p.starts_with(b"JVM\0") && has(b"BJDebugMsg") && !has(b"Unused"));
}

/// The code's files in the order of `[code] sources=` (each mask's by
/// path): structs' `onInit` outside libraries run in that order, as
/// JassHelper's in its text's.
#[test]
fn code_files_in_the_order_of_sources() {
    let tmp = crate::project::tests::TempDir::new("sources-order");
    std::fs::create_dir_all(tmp.0.join("src")).unwrap();
    std::fs::write(tmp.0.join("src/a.j"), "struct A\n    static method onInit takes nothing returns nothing\n    endmethod\nendstruct\n").unwrap();
    std::fs::write(tmp.0.join("src/z.j"), "struct Z\n    static method onInit takes nothing returns nothing\n    endmethod\nendstruct\n").unwrap();
    std::fs::write(tmp.0.join("src/main.j"), "function InitBlizzard takes nothing returns nothing\nendfunction\nnative ExecuteFunc takes string s returns nothing\nfunction main takes nothing returns nothing\n    call InitBlizzard()\nendfunction\nfunction config takes nothing returns nothing\nendfunction\n").unwrap();
    let order = |sources: &str| {
        std::fs::write(tmp.0.join("wc3.bni"), format!("[code]\nsources={sources}\n")).unwrap();
        let b = build_at(&tmp.0, None).unwrap_or_else(|e| panic!("{e:#?}"));
        let text = std::fs::read_to_string(&b.out).unwrap();
        let (a, z) = (text.find("ExecuteFunc(\"s__A_onInit\")"), text.find("ExecuteFunc(\"s__Z_onInit\")"));
        assert!(a.is_some() && z.is_some(), "{text}");
        a < z
    };
    assert!(order("src"));
    assert!(!order("src/z.j,src"));
}

/// A map in its author's AngelScript: its script and what it includes are
/// in the map, never one made; what can't be built with it is an error.
#[test]
fn a_maps_own_angelscript_is_kept_with_its_includes() {
    let tmp = crate::project::tests::TempDir::new("own-as");
    let root = &tmp.0;
    let put = |name: &str, bytes: &[u8]| {
        let p = root.join(name);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, bytes).unwrap();
    };
    put("root/war3map.w3i", &w3i_rs::Info { version: 25, ..Default::default() }.to_bytes().unwrap());
    put("root/war3map.wtg", &empty_wtg());
    put("root/war3map.as", b"#include \"core.as\"\n// #include \"not.as\"\nvoid main() { }\n");
    put("root/core.as", b"#include \"Scripts\\\\Hero.as\"\n");
    put("root/Scripts/Hero.as", b"#include \"Base.as\"\n");
    put("root/Scripts/Base.as", b"void Base() { }\n");
    put("root/Scripts/war3map.as", b"void Copy() { }\n");
    put("wc3.bni", b"[map]\nroot=root\n[build]\nscript=as\n");
    let b = build_at(root, None).unwrap_or_else(|e| panic!("{e:#?}"));
    assert_eq!((b.script.as_str(), b.script_lines), ("war3map.as", 3));
    assert!(b.notes.iter().any(|n| n.contains("with the 3 files it includes")) && b.notes.iter().any(|n| n.contains("doesn't include them: Scripts\\war3map.as")), "{:?}", b.notes);
    let has = |n: &str| storm_rs::archive::MpqArchive::open(&b.out).unwrap().has_file(n);
    assert!(["war3map.as", "core.as", "Scripts\\Hero.as", "Scripts\\Base.as"].iter().all(|n| has(n)));
    assert!(!has("war3map.j") && !has("Scripts\\war3map.as"));
    put("wc3.bni", b"[map]\nroot=root\n[build]\nscript=as\n");
    std::fs::remove_file(root.join("root/Scripts/Base.as")).unwrap();
    assert_eq!(build_at(root, None).unwrap_err(), ["Scripts\\Hero.as:1: #include \"Base.as\": no such file in the project's sources or the map's roots"]);
    // No script to include them: nothing would run.
    std::fs::remove_file(root.join("root/war3map.as")).unwrap();
    std::fs::remove_file(root.join("root/Scripts/war3map.as")).unwrap();
    assert!(build_at(root, None).unwrap_err()[0].contains("no war3map.as"));
}

/// One place for code: JASS and AngelScript in `[code] sources=`, the
/// first made into war3map.j, the second put in with its includes.
#[test]
fn angelscript_of_the_sources_beside_the_jass_made() {
    let tmp = crate::project::tests::TempDir::new("as-sources");
    let root = &tmp.0;
    let put = |name: &str, bytes: &[u8]| {
        let p = root.join(name);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, bytes).unwrap();
    };
    put("root/war3map.w3i", &w3i_rs::Info { version: 25, ..Default::default() }.to_bytes().unwrap());
    put("root/Scripts/Old.as", b"void Old() { }\n");
    put("src/war3map.as", b"#include \"scripts\\\\hero.as\"\n#include \"Scripts\\\\Old.as\"\nvoid main() { }\n");
    put("src/Scripts/Hero.as", b"void Hero() { }\n");
    put("src/Unused.as", b"void Unused() { }\n");
    put("src/skip/Skipped.as", b"void Skipped() { }\n");
    put("src/a.j", b"function A takes nothing returns nothing\nendfunction\n");
    put("wc3.bni", b"[map]\nroot=root\n[code]\nsources=src\nexclude=src/skip\n[build]\nscript=j\n");
    let b = build_at(root, None).unwrap_or_else(|e| panic!("{e:#?}"));
    assert_eq!(b.script, "war3map.j");
    let map = storm_rs::archive::MpqArchive::open(&b.out).unwrap();
    assert!(String::from_utf8(map.read_file("war3map.j").unwrap()).unwrap().contains("function A "));
    assert!(["war3map.as", "Scripts\\Hero.as", "Scripts\\Old.as"].iter().all(|n| map.has_file(n)));
    assert!(["Unused.as", "skip\\Skipped.as", "a.j"].iter().all(|n| !map.has_file(n)));
    assert!(b.notes.iter().any(|n| n.ends_with("doesn't include them: Unused.as")), "{:?}", b.notes);
    // The part a build makes is the editor's to show, too.
    let project = crate::project::load(root, &std::fs::read_to_string(root.join("wc3.bni")).unwrap()).0;
    assert!(super::map_part(&project, true, None).unwrap().is_some());
    // One script: what's made of the JASS and the author's, which calls it.
    put("root/Scripts/common.j", b"type agent extends handle\ntype unit extends agent\n");
    put("root/Scripts/Blizzard.j", b"function InitBlizzard takes nothing returns nothing\nendfunction\n");
    put("src/war3map.as", b"#include \"Scripts\\\\Hero.as\"\nint Two = A(1);\nvoid main() { Hero(); }\nvoid config() { }\nclass C { void main() { } }\n");
    put("src/a.j", b"function A takes integer i returns integer\nreturn i + 1\nendfunction\nfunction Unused takes nothing returns nothing\nendfunction\n");
    put("wc3.bni", b"[map]\nroot=root\n[code]\nsources=src/**/*.as,src/a.j\n[build]\nscript=as\nuglify=1\ndead_code=1\n");
    let b = build_at(root, None).unwrap_or_else(|e| panic!("{e:#?}"));
    let map = storm_rs::archive::MpqArchive::open(&b.out).unwrap();
    let read = |n: &str| String::from_utf8(map.read_file(n).unwrap()).unwrap();
    assert!(b.script == "war3map.as" && !map.has_file("war3map.j") && map.has_file("Scripts\\Hero.as"));
    let made = read("war3map.as");
    assert!(made.starts_with(wc3_build::angelscript::MADE) && made.contains("\n#include \"war3map.own.as\"\n"), "{made}");
    assert!(made.contains("int A(int ") && !made.contains("Unused"), "{made}");
    assert!(made.ends_with("\nvoid main() {\n    wcb__made_main();\n    wcb__own_main();\n}\n\nvoid config() {\n    wcb__made_config();\n    wcb__own_config();\n}\n"), "{made}");
    let own = read("war3map.own.as");
    assert!(own.contains("\nvoid wcb__own_main() { Hero(); }\nvoid wcb__own_config() { }\nclass C { void main() { } }"), "{own}");
    put("wc3.bni", b"[map]\nroot=root\n[code]\nsources=src\n[build]\nscript=lua\n");
    assert!(build_at(root, None).unwrap_err()[0].contains("the project has code in AngelScript"));
}

/// An empty `war3map.wtg` and a `war3map.j` with its author's functions:
/// the script is kept; one of World Editor's alone is made anew.
#[test]
fn an_own_script_beside_an_empty_wtg() {
    let tmp = crate::project::tests::TempDir::new("empty-wtg");
    let root = &tmp.0;
    std::fs::create_dir_all(root.join("root")).unwrap();
    std::fs::write(root.join("root/war3map.w3i"), w3i_rs::Info { version: 25, ..Default::default() }.to_bytes().unwrap()).unwrap();
    std::fs::write(root.join("root/war3map.wtg"), empty_wtg()).unwrap();
    std::fs::write(root.join("wc3.bni"), "[map]\nroot=root\n").unwrap();
    let script = |own: &str| format!("function CreateAllUnits takes nothing returns nothing\nendfunction\nfunction Unit000001_DropItems takes nothing returns nothing\nendfunction\n{own}function main takes nothing returns nothing\nendfunction\n");
    std::fs::write(root.join("root/war3map.j"), script("function Mine takes nothing returns nothing\nendfunction\n")).unwrap();
    assert!(build_at(root, None).unwrap().notes.iter().any(|n| n.contains("kept as it is")));
    std::fs::write(root.join("root/war3map.j"), script("")).unwrap();
    assert!(!build_at(root, None).unwrap().notes.iter().any(|n| n.contains("kept as it is")));
}

/// The minimap a root has: `[build] keep=` puts it in the map.
#[test]
fn a_roots_minimap_is_kept_when_asked() {
    let tmp = crate::project::tests::TempDir::new("keep");
    let root = &tmp.0;
    std::fs::create_dir_all(root.join("root")).unwrap();
    std::fs::write(root.join("root/war3map.w3i"), w3i_rs::Info { version: 25, ..Default::default() }.to_bytes().unwrap()).unwrap();
    std::fs::write(root.join("root/war3mapMap.blp"), b"drawn").unwrap();
    let drawn = |bni: &str| {
        std::fs::write(root.join("wc3.bni"), bni).unwrap();
        let b = build_at(root, None).unwrap();
        storm_rs::archive::MpqArchive::open(&b.out).unwrap().read_file("war3mapMap.blp").ok()
    };
    assert_eq!(drawn("[map]\nroot=root\n[build]\nkeep=war3mapMap.blp,war3map.mmp\n").as_deref(), Some(&b"drawn"[..]));
    assert_ne!(drawn("[map]\nroot=root\n[build]\n").as_deref(), Some(&b"drawn"[..]));
    let (_, issues) = crate::project::load(root, "[map]\nroot=root\n[build]\nkeep=war3map.w3e\n");
    assert!(issues.iter().any(|i| i.message.contains("'keep' is of")), "{issues:?}");
}

/// World Editor's shadows are in a map the original game runs; in jvm's
/// and in AngelScript's without UjAPI only when `keep=` asks.
#[test]
fn baked_shadows_are_the_original_games() {
    let tmp = crate::project::tests::TempDir::new("shadows");
    let root = &tmp.0;
    let put = |name: &str, bytes: &[u8]| {
        std::fs::create_dir_all(root.join(name).parent().unwrap()).unwrap();
        std::fs::write(root.join(name), bytes).unwrap();
    };
    put("root/war3map.w3i", &w3i_rs::Info { version: 25, ..Default::default() }.to_bytes().unwrap());
    put("root/war3map.shd", b"World Editor's");
    put(".generated/war3map.shd", b"made");
    put("root/war3map.as", b"void main() { }\n");
    put("uj/UjAPI.mpq", b"");
    let shadows = |bni: &str| {
        let (project, issues) = crate::project::load(root, bni);
        assert!(!project.builds.is_empty(), "{issues:?}");
        let (files, _) = map_files(&project, &project.builds[0], &Lookup::of(&project).open().0, &root.join("out.w3x")).unwrap();
        match files.get("war3map.shd") {
            Some((_, From::Disk(p))) => String::from_utf8(std::fs::read(p).unwrap()).unwrap(),
            Some(_) => panic!("of an archive"),
            None => String::new(),
        }
    };
    let bni = |build: &str| format!("[map]\nroot=root\n[build]\n{build}");
    assert_eq!(shadows(&bni("")), "made");
    assert_eq!(shadows(&bni("script=jvm\n")), "");
    assert_eq!(shadows(&bni("script=as\n")), "");
    assert_eq!(shadows(&format!("[project]\ngame=uj\n{}", bni("script=as\n"))), "made");
    assert_eq!(shadows(&bni("script=jvm\nkeep=war3map.shd\n")), "World Editor's");
}

/// World Editor's `war3map.wtg` of a map with no triggers.
fn empty_wtg() -> Vec<u8> {
    [&b"WTG!"[..], &[7u32, 0, 2, 0, 0].iter().flat_map(|n| n.to_le_bytes()).collect::<Vec<u8>>()].concat()
}

/// The natives a script declares that the game hasn't: said, and none
/// when there's no common.j to know by.
#[test]
fn natives_the_game_has_not() {
    let read = |n: &str| match n {
        "Scripts\\common.j" => Some(b"native KillUnit takes integer u returns nothing\n".to_vec()),
        "Scripts\\common.ai" => Some(b"native DebugS takes string s returns nothing\n".to_vec()),
        _ => None,
    };
    let script = "native KillUnit takes integer u returns nothing\nnative DebugS takes string s returns nothing\nnative HideCLayer takes integer f returns nothing\nfunction main takes nothing returns nothing\nendfunction\n";
    let foreign = foreign_natives(script, &read);
    assert_eq!(foreign, ["HideCLayer"]);
    assert_eq!(foreign_said(&foreign), "war3map.j declares 1 native the project's game hasn't (HideCLayer)");
    assert!(foreign_natives(script, &|_| None).is_empty());
}
