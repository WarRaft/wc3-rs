//! AngelScript's compiler's worker as the server runs it: a process
//! (`wc3-server as-worker`), killed for a newer text, the newest built.

use std::path::PathBuf;

use wc3_server::as_worker::{Job, Spawn, Workers};
use wc3_server::game::Lookup;

fn worker() -> Spawn {
    Spawn::Process(PathBuf::from(env!("CARGO_BIN_EXE_wc3-server")))
}

/// Natives enough that registering them takes a while (a build to kill).
fn many_natives(n: usize) -> String {
    let mut s = String::from("type agent extends handle\ntype unit extends agent\n");
    for i in 0..n {
        s.push_str(&format!("native N{i} takes unit u, integer a, real b returns real\n"));
    }
    s
}

fn job(natives: &str, script: &str) -> Job {
    Job {
        natives: vec![("common.j".into(), natives.into())],
        script: ("war3map.as".into(), script.into()),
        script_name: "war3map.as".into(),
        read: Box::new(|_| None),
    }
}

fn errors(done: &wc3_server::as_worker::Done) -> Vec<(u32, String)> {
    done.messages.iter().filter(|m| m.kind == as_cpp::Kind::Error).map(|m| (m.row, m.text.clone())).collect()
}

#[test]
fn a_newer_text_kills_the_build_and_is_built() {
    let mut w = Workers::default();
    w.set_spawn(worker());
    let lookup = Lookup::default();
    let natives = many_natives(30000);
    w.submit(&lookup, job(&natives, "void main() { float x = Jass::N1(nil, 1, 2.0f); int a = first; }\n"));
    std::thread::sleep(std::time::Duration::from_millis(100));
    w.submit(&lookup, job(&natives, "void main() {\n    int b = second;\n}\n"));
    let done = w.wait();
    assert_eq!(w.kills(), 1, "the first build killed");
    assert_eq!(done.len(), 1);
    let e = errors(&done[0]);
    assert!(e.iter().any(|(row, t)| *row == 2 && t.contains("second")), "{e:?}");
    assert!(!e.iter().any(|(_, t)| t.contains("first")), "{e:?}");
    // The same natives: kept, nothing to register.
    w.submit(&lookup, job(&natives, "void main() { float x = Jass::N29999(nil, 1, 2.0f); }\n"));
    let done = w.wait();
    assert_eq!(errors(&done[0]), Vec::new());
    // Other natives (common.j changed): registered again.
    w.submit(&lookup, job(&many_natives(1), "void main() { float x = Jass::N29999(nil, 1, 2.0f); }\n"));
    let done = w.wait();
    assert!(errors(&done[0]).iter().any(|(_, t)| t.contains("N29999")), "{:?}", errors(&done[0]));
}

#[test]
fn a_worker_that_dies_is_said_and_another_started() {
    let mut w = Workers::default();
    // A program that's no worker: gone at once.
    w.set_spawn(Spawn::Process(PathBuf::from("/usr/bin/true")));
    let lookup = Lookup::default();
    w.submit(&lookup, job("", "void main() {}\n"));
    let done = w.wait();
    let e = errors(&done[0]);
    assert!(e.iter().any(|(row, t)| *row == 1 && t.contains("crashed")), "{e:?}");
    // The real one: built.
    let mut w2 = Workers::default();
    w2.set_spawn(worker());
    w2.submit(&lookup, job("", "void main() { int a = missing; }\n"));
    assert!(errors(&w2.wait()[0]).iter().any(|(_, t)| t.contains("missing")));
}

/// An include is looked for beside the file it's in (`..` a folder up),
/// then from the map's root, as wc3-run has it: `AS\a.as` includes `b.as`
/// beside it and `..\c.as`; `d.as` only the root has, `e.as` none.
#[test]
fn includes_beside_the_file_then_the_root() {
    let mut w = Workers::default();
    w.set_spawn(worker());
    let files: &[(&str, &str)] = &[
        ("AS\\a.as", "#include \"b.as\"\n#include \"..\\\\c.as\"\n#include \"d.as\"\n#include \"e.as\"\nint A() { return B() + C() + D(); }\n"),
        ("AS\\b.as", "int B() { return 1; }\n"),
        ("c.as", "int C() { return 2; }\n"),
        ("d.as", "int D() { return 3; }\n"),
    ];
    let files: Vec<(String, String)> = files.iter().map(|(n, t)| (n.to_string(), t.to_string())).collect();
    let job = Job {
        natives: vec![("common.j".into(), String::new())],
        script: ("/map/war3map.as".into(), "#include \"AS\\\\a.as\"\nvoid main() { int x = A(); }\n".into()),
        script_name: "war3map.as".into(),
        read: Box::new(move |name| files.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(n, t)| (format!("/map/{}", n.replace('\\', "/")), t.clone()))),
    };
    w.submit(&Lookup::default(), job);
    let said = errors(&w.wait()[0]);
    assert!(said.iter().any(|(_, t)| t.contains("\"e.as\"")), "{said:?}");
    assert!(!said.iter().any(|(_, t)| ["b.as", "c.as", "d.as", "matching"].iter().any(|n| t.contains(n))), "{said:?}");
}
