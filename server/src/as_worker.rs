//! AngelScript's compiler beside the server, one worker per map (its
//! lookup), as rust-analyzer's flycheck runs `cargo check`: a newer text
//! while it builds kills it (a build can't be stopped otherwise) and a new
//! one is started; one that crashes takes nothing else down.
//!
//! A worker keeps its engine, the natives registered (3900 of UjAPI's take
//! ~0.2 s), while their texts stay the same: they're read for every build
//! and told by a hash, so a changed `common.j` is registered again. Its
//! `#include`s it asks of the server, which reads them as the editor has
//! them (unsaved text too). Its results come back as they're made: the
//! server's loop isn't kept waiting.
//!
//! The worker is `wc3 as-worker` (JSON lines on its stdin and stdout), or a
//! thread with pipes where no process is wanted (tests, `wc3 mcp`): that
//! one isn't killed, a build no longer wanted is left to end and dropped.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};

use crate::game::Lookup;

/// How a worker is started.
#[derive(Clone, Debug, Default)]
pub enum Spawn {
    /// A thread of this process.
    #[default]
    Thread,
    /// `program as-worker`, a process of its own.
    Process(PathBuf),
}

/// A file read for the worker: its section's name and its text.
pub type Read = Box<dyn Fn(&str) -> Option<(String, String)> + Send>;

/// What to build: the natives' JASS files (name, text), the map's script
/// (name, text) and its name in the map, and how the map's files are read
/// (a name in the map → the section's name and text): its includes, each
/// beside the file it's in, else from the root (`include_places`).
pub struct Job {
    pub natives: Vec<(String, String)>,
    pub script: (String, String),
    pub script_name: String,
    pub read: Read,
}

/// A build done: the map it's of and what the compiler said.
pub struct Done {
    pub lookup: Lookup,
    pub messages: Vec<as_cpp::Message>,
}

/// The workers, one per map.
#[derive(Default)]
pub struct Workers {
    spawn: Spawn,
    checkers: HashMap<Lookup, Checker>,
    /// Builds done, from the checkers' threads (the workspace is shared
    /// between threads: the receiver under a lock).
    done: Option<(Sender<Built>, Mutex<Receiver<Built>>)>,
    /// Each map's newest build asked for (what's older is dropped).
    pending: HashMap<Lookup, u64>,
    next: u64,
    /// How many workers were killed building an older text.
    kills: usize,
    /// Told when a build is done (the server's loop woken).
    notify: Option<Arc<dyn Fn() + Send + Sync>>,
}

/// A build done, of a map, its generation.
type Built = (Lookup, u64, Vec<as_cpp::Message>);

struct Checker {
    jobs: Sender<(u64, u64, Job)>,
    latest: Arc<AtomicU64>,
    busy: Arc<AtomicBool>,
    killed: Arc<AtomicBool>,
    child: Arc<Mutex<Option<Child>>>,
}

impl Workers {
    pub fn set_spawn(&mut self, spawn: Spawn) {
        self.spawn = spawn;
    }

    pub fn set_notify(&mut self, notify: Arc<dyn Fn() + Send + Sync>) {
        self.notify = Some(notify);
    }

    /// `job` built for the map `lookup`, what it's building now no longer
    /// wanted (its worker killed).
    pub fn submit(&mut self, lookup: &Lookup, job: Job) {
        self.next += 1;
        let generation = self.next;
        self.pending.insert(lookup.clone(), generation);
        let key = {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            job.natives.hash(&mut h);
            h.finish()
        };
        let done = self
            .done
            .get_or_insert_with(|| {
                let (tx, rx) = channel();
                (tx, Mutex::new(rx))
            })
            .0
            .clone();
        let (spawn, notify) = (self.spawn.clone(), self.notify.clone());
        let checker = self.checkers.entry(lookup.clone()).or_insert_with(|| {
            let (jobs, inbox) = channel();
            let c = Checker {
                jobs,
                latest: Arc::default(),
                busy: Arc::default(),
                killed: Arc::default(),
                child: Arc::default(),
            };
            let (latest, busy, killed, child, lookup) = (c.latest.clone(), c.busy.clone(), c.killed.clone(), c.child.clone(), lookup.clone());
            std::thread::spawn(move || check(inbox, lookup, spawn, latest, busy, killed, child, done, notify));
            c
        });
        checker.latest.store(generation, Ordering::SeqCst);
        if checker.busy.load(Ordering::SeqCst)
            && let Some(child) = checker.child.lock().unwrap_or_else(|e| e.into_inner()).as_mut()
        {
            checker.killed.store(true, Ordering::SeqCst);
            if child.kill().is_ok() {
                self.kills += 1;
            }
        }
        let _ = checker.jobs.send((generation, key, job));
    }

    /// How many workers were killed building an older text.
    pub fn kills(&self) -> usize {
        self.kills
    }

    /// Whether a build asked for isn't done yet.
    pub fn pending(&self) -> bool {
        !self.pending.is_empty()
    }

    /// The builds done since (the newest of each map only).
    pub fn take(&mut self) -> Vec<Done> {
        let mut out = Vec::new();
        while let Some(Ok(d)) = self.done.as_ref().map(|(_, r)| r.lock().unwrap_or_else(|e| e.into_inner()).try_recv()) {
            self.keep(d, &mut out);
        }
        out
    }

    /// Waits for every build asked for.
    pub fn wait(&mut self) -> Vec<Done> {
        let mut out = Vec::new();
        while self.pending() {
            let Some(Ok(d)) = self.done.as_ref().map(|(_, r)| r.lock().unwrap_or_else(|e| e.into_inner()).recv()) else { break };
            self.keep(d, &mut out);
        }
        out
    }

    fn keep(&mut self, (lookup, generation, messages): Built, out: &mut Vec<Done>) {
        if self.pending.get(&lookup) == Some(&generation) {
            self.pending.remove(&lookup);
            out.retain(|d| d.lookup != lookup);
            out.push(Done { lookup, messages });
        }
    }
}

impl Drop for Workers {
    fn drop(&mut self) {
        for c in self.checkers.values() {
            if let Some(child) = c.child.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
                let _ = child.kill();
            }
        }
    }
}

/// A worker's pipes.
type Conn = (Box<dyn Write + Send>, Box<dyn BufRead + Send>);

/// A map's checker: builds its newest job in its worker, a new worker
/// when there's none (killed, crashed, or the first).
#[allow(clippy::too_many_arguments)]
fn check(
    inbox: Receiver<(u64, u64, Job)>,
    lookup: Lookup,
    spawn: Spawn,
    latest: Arc<AtomicU64>,
    busy: Arc<AtomicBool>,
    killed: Arc<AtomicBool>,
    child: Arc<Mutex<Option<Child>>>,
    done: Sender<Built>,
    notify: Option<Arc<dyn Fn() + Send + Sync>>,
) {
    let mut conn: Option<Conn> = None;
    let mut registered: Option<u64> = None;
    while let Ok(mut job) = inbox.recv() {
        while let Ok(newer) = inbox.try_recv() {
            job = newer;
        }
        let (generation, key, job) = job;
        let messages = loop {
            if latest.load(Ordering::SeqCst) != generation {
                break None;
            }
            busy.store(true, Ordering::SeqCst);
            let result = build(&mut conn, &mut registered, &spawn, &child, key, &job);
            busy.store(false, Ordering::SeqCst);
            if let Some(m) = result {
                break Some(m);
            }
            // The worker's gone: killed for a newer text (that one's built
            // next), or it crashed on this one.
            conn = None;
            registered = None;
            if let Some(mut c) = child.lock().unwrap_or_else(|e| e.into_inner()).take() {
                let _ = c.kill();
                let _ = c.wait();
            }
            if !killed.swap(false, Ordering::SeqCst) {
                let section = job.script.0.clone();
                break Some(vec![as_cpp::Message {
                    section,
                    row: 1,
                    col: 1,
                    kind: as_cpp::Kind::Error,
                    text: "AngelScript's compiler stopped (crashed) building this text".into(),
                }]);
            }
        };
        if let Some(messages) = messages
            && done.send((lookup.clone(), generation, messages)).is_ok()
            && let Some(n) = &notify
        {
            n();
        }
    }
}

/// `job` built now, waited for: in a process of its own when this is the
/// program that has the worker, else in a thread.
pub fn build_now(job: Job) -> Vec<as_cpp::Message> {
    let mut workers = Workers::default();
    if let Some(program) = crate::test_map::program() {
        workers.set_spawn(Spawn::Process(program));
    }
    workers.submit(&Lookup::default(), job);
    workers.wait().into_iter().flat_map(|d| d.messages).collect()
}

/// `job` built in the worker (one started when there's none): what the
/// compiler said; none when the worker's gone.
fn build(conn: &mut Option<Conn>, registered: &mut Option<u64>, spawn: &Spawn, child: &Mutex<Option<Child>>, key: u64, job: &Job) -> Option<Vec<as_cpp::Message>> {
    if conn.is_none() {
        *conn = Some(start(spawn, child)?);
    }
    let (to, from) = conn.as_mut()?;
    if *registered != Some(key) {
        send(to, &json!({ "natives": job.natives }))?;
        *registered = Some(key);
    }
    send(to, &json!({ "build": [job.script.0, job.script.1] }))?;
    // Each section's name in the map, for what it includes.
    let mut in_map: HashMap<String, String> = HashMap::from([(job.script.0.clone(), job.script_name.clone())]);
    loop {
        let mut line = String::new();
        if from.read_line(&mut line).ok()? == 0 {
            return None;
        }
        let v: Value = serde_json::from_str(&line).ok()?;
        if let Some(name) = v.get("include").and_then(Value::as_str) {
            let from = v.get("from").and_then(Value::as_str).and_then(|f| in_map.get(f)).cloned().unwrap_or_default();
            let found = crate::angelscript::include_places(name, &from).into_iter().find_map(|at| (job.read)(&at).map(|f| (at, f)));
            let file = match found {
                Some((at, (n, t))) => {
                    in_map.insert(n.clone(), at);
                    json!([n, t])
                }
                None => Value::Null,
            };
            send(to, &json!({ "file": file }))?;
        } else if let Some(said) = v.get("messages").and_then(Value::as_array) {
            return Some(said.iter().filter_map(message).collect());
        }
    }
}

fn start(spawn: &Spawn, child: &Mutex<Option<Child>>) -> Option<Conn> {
    match spawn {
        Spawn::Process(program) => {
            let mut c = Command::new(program).arg("as-worker").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
            let (to, from) = (c.stdin.take()?, c.stdout.take()?);
            *child.lock().unwrap_or_else(|e| e.into_inner()) = Some(c);
            Some((Box::new(to), Box::new(BufReader::new(from))))
        }
        Spawn::Thread => {
            let (their_in, to) = std::io::pipe().ok()?;
            let (from, their_out) = std::io::pipe().ok()?;
            std::thread::spawn(move || serve(BufReader::new(their_in), their_out));
            Some((Box::new(to), Box::new(BufReader::new(from))))
        }
    }
}

fn send(to: &mut Box<dyn Write + Send>, v: &Value) -> Option<()> {
    writeln!(to, "{v}").ok()?;
    to.flush().ok()
}

fn message(v: &Value) -> Option<as_cpp::Message> {
    let kind = match v.get("kind")?.as_u64()? {
        0 => as_cpp::Kind::Error,
        1 => as_cpp::Kind::Warning,
        _ => as_cpp::Kind::Information,
    };
    Some(as_cpp::Message {
        section: v.get("section")?.as_str()?.into(),
        row: v.get("row")?.as_u64()? as u32,
        col: v.get("col")?.as_u64()? as u32,
        kind,
        text: v.get("text")?.as_str()?.into(),
    })
}

/// The worker (`wc3 as-worker`): requests from `input` answered on
/// `output` until `input` ends. `{"natives": [[name, text] ...]}` makes its
/// engine again with them registered; `{"build": [name, text]}` builds the
/// map's script, each `#include` asked (`{"include": name}`, answered
/// `{"file": [section, text]}` or `{"file": null}`), and answers
/// `{"messages": [...]}`.
pub fn serve(input: impl BufRead, mut output: impl Write) {
    let mut engine: Option<as_cpp::Engine> = None;
    let mut problems: Vec<String> = Vec::new();
    let mut lines = input.lines();
    while let Some(Ok(line)) = lines.next() {
        let Ok(req) = serde_json::from_str::<Value>(&line) else { continue };
        if let Some(natives) = req.get("natives").and_then(Value::as_array) {
            let files: Vec<(String, String)> = natives.iter().filter_map(|f| Some((f.get(0)?.as_str()?.to_string(), f.get(1)?.as_str()?.to_string()))).collect();
            let refs: Vec<(&str, &str)> = files.iter().map(|(n, t)| (n.as_str(), t.as_str())).collect();
            let mut e = as_cpp::Engine::new();
            problems = as_cpp::wc3::register(&mut e, &refs).1;
            engine = Some(e);
            continue;
        }
        let Some(build) = req.get("build") else { continue };
        let (Some(name), Some(text)) = (build.get(0).and_then(Value::as_str), build.get(1).and_then(Value::as_str)) else { continue };
        let e = engine.get_or_insert_with(|| {
            let mut e = as_cpp::Engine::new();
            as_cpp::wc3::register(&mut e, &[]);
            e
        });
        let messages = {
            let out = &mut output;
            let lines = &mut lines;
            let mut include = |inc: &str, from: &str| -> Option<(String, Vec<u8>)> {
                writeln!(out, "{}", json!({ "include": inc, "from": from })).ok()?;
                out.flush().ok()?;
                let answer: Value = serde_json::from_str(&lines.next()?.ok()?).ok()?;
                let file = answer.get("file")?;
                Some((file.get(0)?.as_str()?.to_string(), file.get(1)?.as_str()?.as_bytes().to_vec()))
            };
            e.build("war3map", &[(name, text.as_bytes())], &[], &mut include).1
        };
        let said: Vec<Value> = problems
            .iter()
            .map(|p| json!({ "section": name, "row": 0, "col": 0, "kind": 1, "text": format!("registering the natives: {p}") }))
            .chain(messages.iter().map(|m| {
                let kind = match m.kind {
                    as_cpp::Kind::Error => 0,
                    as_cpp::Kind::Warning => 1,
                    as_cpp::Kind::Information => 2,
                };
                json!({ "section": m.section, "row": m.row, "col": m.col, "kind": kind, "text": m.text })
            }))
            .collect();
        if writeln!(output, "{}", json!({ "messages": said })).and_then(|()| output.flush()).is_err() {
            return;
        }
    }
}

/// `wc3 as-worker`: [`serve`] over this process's stdin and stdout.
pub fn run_stdio() {
    serve(std::io::stdin().lock(), std::io::stdout().lock());
}
