//! Hashtables, for the Console view: what the code saves by a frame's, a
//! timer's handle and loads as it's clicked, as it fires. As 1.26a has
//! them (wc3-run's `tests/maps/code-hashtables`): a place keeps one of
//! each type; a null handle isn't kept, what was there stays; a handle
//! asked as another type's, or destroyed, is null; a table flushed whole
//! keeps nothing more.

use super::*;

/// A handle's number here: the first one's. The game's are others.
const FIRST: i64 = 0x10_0000;
/// As many tables as the game has at once.
const MOST: usize = 256;

/// `ORIGIN_FRAME_...`, their numbers.
const ORIGINS: [(&str, i64); 19] = [
    ("GAME_UI", 0),
    ("COMMAND_BUTTON", 1),
    ("HERO_BAR", 2),
    ("HERO_BUTTON", 3),
    ("HERO_HP_BAR", 4),
    ("HERO_MANA_BAR", 5),
    ("ITEM_BUTTON", 7),
    ("MINIMAP", 8),
    ("MINIMAP_BUTTON", 9),
    ("SYSTEM_BUTTON", 10),
    ("PORTRAIT", 16),
    ("WORLD_FRAME", 17),
    ("TIME_OF_DAY_INDICATOR", 23),
    ("INFO_BAR", 26),
    ("COMMAND_BAR", 27),
    ("RESOURCE_BAR", 28),
    ("UPPERBUTTON_BAR", 31),
    ("UPPERBUTTON_BAR_BUTTON", 32),
    ("PEON_BAR", 33),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Type {
    Integer,
    Real,
    Boolean,
    Text,
    Handle,
}

#[derive(Debug, Default)]
struct Table {
    gone: bool,
    /// What's at a place (a value not known: None), or that nothing is.
    kept: HashMap<(i64, i64, Type), Option<Option<Val>>>,
    /// Something's saved or removed where isn't known: somewhere under a
    /// parent key, or anywhere (None).
    unsure: HashSet<Option<i64>>,
}

#[derive(Debug, Default)]
pub(super) struct Tables {
    all: Vec<Table>,
    /// The handles whose numbers were asked.
    handles: Vec<Val>,
}

/// Does it change what a hashtable keeps?
pub(super) fn saves(name: &str) -> bool {
    let of = |start: &str| name.strip_prefix(start).is_some_and(|t| t.ends_with("Handle") || ["Integer", "Real", "Boolean", "Str", "String"].contains(&t));
    of("Save") || of("RemoveSaved") || matches!(name, "FlushParentHashtable" | "FlushChildHashtable")
}

impl Table {
    fn at(&self, at: (i64, i64, Type)) -> Option<Option<Option<Val>>> {
        match self.kept.get(&at) {
            Some(v) => Some(v.clone()),
            None if self.unsure.contains(&None) || self.unsure.contains(&Some(at.0)) => None,
            None => Some(None),
        }
    }

    /// Nothing known of what's under `parent`, or of anything.
    fn forget(&mut self, parent: Option<i64>) {
        self.kept.retain(|k, _| parent.is_some_and(|p| p != k.0));
        self.unsure.insert(parent);
    }
}

impl Run<'_> {
    /// A hashtable's native; None: it's none. `of`: the table's variable.
    pub(super) fn table(&mut self, name: &str, v: &[Option<Val>], of: Option<&str>, line: usize) -> Option<Option<Val>> {
        let first = v.first().cloned().flatten();
        match name {
            "InitHashtable" => {
                let all = &mut self.tables.all;
                if all.iter().filter(|t| !t.gone).count() >= MOST {
                    self.note(line, &format!("{MOST} hashtables there are: no more, null"));
                    return Some(Some(Val::Null));
                }
                all.push(Table::default());
                return Some(Some(Val::Table(all.len() - 1)));
            }
            "StringHash" => {
                return Some(match first {
                    Some(Val::Text(t)) => Some(Val::Int(jass_rs::string_hash::string_hash(t.as_bytes()).into())),
                    Some(Val::Null) => Some(Val::Int(0)),
                    _ => None,
                });
            }
            "GetHandleId" => {
                let v = match first {
                    Some(Val::Frame(f)) => Val::Frame(self.same(&f)),
                    Some(v) => v,
                    None => return Some(None),
                };
                return Some(Some(Val::Int(match v {
                    Val::Null => 0,
                    Val::Event(i) | Val::Const(i) => i,
                    Val::Point(i) | Val::Align(i) => i.into(),
                    Val::Origin(o) => match ORIGINS.iter().find(|n| o.strip_prefix("ORIGIN_FRAME_") == Some(n.0)) {
                        Some(n) => n.1,
                        None => return Some(None),
                    },
                    Val::Int(_) | Val::Real(_) | Val::Bool(_) | Val::Text(_) | Val::Object(..) => return Some(None),
                    v => {
                        let all = &mut self.tables.handles;
                        let i = all.iter().position(|h| *h == v).unwrap_or_else(|| {
                            all.push(v);
                            all.len() - 1
                        });
                        FIRST + i as i64
                    }
                })));
            }
            "I2S" => {
                if let Some(Val::Int(i)) = first
                    && (FIRST..FIRST + self.tables.handles.len() as i64).contains(&i)
                {
                    self.note(line, "a handle's number: the game's is another");
                }
                return None;
            }
            _ => {}
        }
        let (does, ty) = ["Save", "Load", "HaveSaved", "RemoveSaved", "Flush"].iter().find_map(|d| Some((*d, name.strip_prefix(d)?)))?;
        let whole = ty == "ParentHashtable";
        let kind = match ty {
            "Integer" => Type::Integer,
            "Real" => Type::Real,
            "Boolean" => Type::Boolean,
            "Str" | "String" => Type::Text,
            t if does != "Flush" && t.ends_with("Handle") => Type::Handle,
            "ParentHashtable" | "ChildHashtable" if does == "Flush" => Type::Handle,
            _ => return None,
        };
        let int = |i: usize| if let Some(Some(Val::Int(n))) = v.get(i) { Some(*n) } else { None };
        // What there is where nothing's kept.
        let none = || match (does, kind) {
            ("Save", Type::Text | Type::Handle) | ("HaveSaved", _) => Some(Val::Bool(false)),
            ("Load", Type::Integer) => Some(Val::Int(0)),
            ("Load", Type::Real) => Some(Val::Real(0.0)),
            ("Load", Type::Boolean) => Some(Val::Bool(false)),
            ("Load", Type::Text) => Some(Val::Text(String::new())),
            ("Load", Type::Handle) => Some(Val::Null),
            _ => None,
        };
        let t = match first {
            Some(Val::Table(t)) => t,
            Some(Val::Null) => return Some(none()),
            _ => {
                if saves(name) {
                    self.note(line, "which hashtable isn't known without the game");
                }
                return Some(None);
            }
        };
        if self.tables.all[t].gone {
            if does == "Save" {
                self.note(line, "the hashtable is flushed whole (FlushParentHashtable): it keeps nothing more");
            }
            return Some(none());
        }
        let parent = int(1);
        if does == "Flush" {
            let table = &mut self.tables.all[t];
            match parent {
                _ if whole => *table = Table { gone: true, ..Table::default() },
                Some(p) => {
                    table.kept.retain(|k, _| k.0 != p);
                    table.unsure.remove(&Some(p));
                }
                None => {
                    table.forget(None);
                    self.note(line, "what's flushed isn't known without the game: nor what the hashtable keeps after");
                }
            }
            return Some(None);
        }
        let Some(at) = parent.zip(int(2)).map(|(p, c)| (p, c, kind)) else {
            if matches!(does, "Save" | "RemoveSaved") {
                self.tables.all[t].forget(parent);
                self.note(line, "where it's saved isn't known without the game: nor what the hashtable keeps after");
            }
            return Some(None);
        };
        let kept = self.tables.all[t].at(at);
        Some(match does {
            "Save" => {
                let v = v.get(3).cloned().flatten();
                if kind == Type::Handle && v == Some(Val::Null) {
                    return Some(Some(Val::Bool(false)));
                }
                let v = match v {
                    Some(Val::Int(i)) if kind == Type::Real => Some(Val::Real(i as f64)),
                    // (Loaded, it's empty.)
                    Some(Val::Null) if kind == Type::Text => Some(Val::Text(String::new())),
                    Some(Val::Frame(f)) => Some(Val::Frame(self.same(&f))),
                    v => v,
                };
                self.tables.all[t].kept.insert(at, Some(v));
                matches!(kind, Type::Text | Type::Handle).then_some(Val::Bool(true))
            }
            "RemoveSaved" => {
                self.tables.all[t].kept.insert(at, None);
                None
            }
            _ => match kept? {
                None => {
                    if let Some(of) = of.filter(|of| self.elsewhere.contains(format!("{of}[]").as_str())) {
                        self.note(line, &format!("nothing is in {of} there by what's run here: other code saves in it too"));
                    }
                    none()
                }
                Some(v) if does == "HaveSaved" => (kind != Type::Handle || v.is_some()).then_some(Val::Bool(true)),
                Some(v) if kind == Type::Handle => self.handle(ty, v?),
                Some(v) => v,
            },
        })
    }

    /// A handle kept, asked as `ty` (`TimerHandle`): another type's, one
    /// destroyed is null.
    fn handle(&self, ty: &str, v: Val) -> Option<Val> {
        let (own, gone): (&[&str], bool) = match &v {
            Val::Timer(t) => (&["Timer"], self.timers.gone(*t)),
            Val::Trigger(t) => (&["Trigger"], self.events.gone(*t)),
            Val::Table(t) => (&["Hashtable"], self.tables.all[*t].gone),
            Val::Player(_) => (&["Player"], false),
            Val::Unit(_) => (&["Unit", "Widget"], false),
            Val::Item(..) => (&["Item", "Widget"], false),
            Val::Group(_) => (&["Group"], false),
            Val::Location(_) => (&["Location"], self.place_gone(&v)),
            Val::Rect(_) => (&["Rect"], self.place_gone(&v)),
            Val::Region(_) => (&["Region"], false),
            Val::Tree(t) => (&["Destructable", "Widget"], self.trees.all[*t].gone),
            Val::Fog(m) => (&["FogModifier"], self.fog_gone(*m)),
            Val::Dialog(_) => (&["Dialog"], false),
            Val::Button(_) => (&["Button"], false),
            Val::Frame(_) => (&["Frame"], false),
            Val::Code(_) => (&["BooleanExpr", "TriggerCondition"], false),
            _ => return None,
        };
        Some(if !gone && ty.strip_suffix("Handle").is_some_and(|t| own.contains(&t)) { v } else { Val::Null })
    }

    /// A call not run: what it would have changed isn't known.
    pub(super) fn forget_saved(&mut self, name: &str, args: &[Expr], line: usize) {
        if !saves(name) {
            return;
        }
        // (Asking it runs none of the code.)
        let mut of = |i: usize| args.get(i).filter(|e| !called(e, &|n| !matches!(n, "GetHandleId" | "StringHash"))).and_then(|e| self.value(e, line)).map(Val::plain);
        let (Some(Val::Table(t)), parent) = (of(0), of(1)) else { return };
        self.tables.all[t].forget(if let Some(Val::Int(p)) = parent { Some(p) } else { None });
    }
}
