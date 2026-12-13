//! vJASS's structs for [`super`]: the project's with the modules they
//! take in, an instance a number as JassHelper makes them ([`super::Val::
//! Object`] keeps which struct it's of), a field a global by its struct's
//! name (`Lib.S.x`, an instance's `Lib.S.x#3`). A method goes by its
//! instance's struct; a struct's own private one, or one no `stub`, called
//! of `this` is its own, as JassHelper has it.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use jass_rs::ast::{Access, BinOp, Expr, ExprKind, FunctionDecl, GlobalDecl, Span, Stmt, StructMember, TopLevel, all_members};

use super::{Func, Key, Run, Scope, Val, binary};

#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    Struct,
    /// `extends array`: its instances any numbers.
    Array,
    Interface,
    Module,
}

/// A struct, an interface or a module as its file declares it.
#[derive(Debug, Clone)]
pub(super) struct TypeCode {
    name: String,
    scope: Rc<str>,
    plain: String,
    access: Access,
    kind: Kind,
    extends: Option<String>,
    fields: Vec<Rc<GlobalDecl>>,
    methods: Vec<Func>,
    implements: Vec<String>,
}

/// One with its modules'.
#[derive(Debug)]
pub(super) struct Type {
    name: String,
    scope: Rc<str>,
    plain: String,
    access: Access,
    kind: Kind,
    parent: Option<usize>,
    /// How each is declared, where its type's name is looked for.
    fields: HashMap<String, (Rc<GlobalDecl>, Rc<str>)>,
    methods: HashMap<String, usize>,
}

#[derive(Debug, Default)]
pub(super) struct Types {
    all: Vec<Type>,
    /// How many instances each family has, by its root.
    made: HashMap<usize, i64>,
    /// Instances whose fields aren't known.
    given: HashSet<(usize, i64)>,
}

/// A field that has a frame (None: not known which), as set by the
/// function's statement `top`.
#[derive(Debug)]
pub(super) struct Held {
    pub(super) top: usize,
    /// Its struct.
    class: usize,
    pub(super) root: usize,
    /// Whose (0: the struct's, static).
    pub(super) id: i64,
    /// With its index.
    pub(super) name: String,
    private: bool,
    pub(super) frame: Option<Key>,
    /// A static one's struct as the function shown says it.
    pub(super) of: Option<String>,
    /// May the function shown say it of an instance? Of which structs'.
    pub(super) sees: bool,
    pub(super) family: Vec<usize>,
}

impl Held {
    /// For a function of `class`, if it's a method.
    pub(super) fn seen_by(&mut self, types: &Types, class: Option<usize>) {
        let t = &types.all[self.class];
        let within = class.is_some_and(|c| types.line(c).contains(&self.class));
        let may = !self.private || class == Some(self.class);
        if self.id == 0 {
            self.of = if within && may { Some("thistype".into()) } else { (may && t.access == Access::Default).then(|| t.plain.clone()) };
        } else {
            self.sees = may;
            self.family = (0..types.all.len()).filter(|c| types.line(*c).contains(&self.class)).collect();
        }
    }
}

/// What a name after a dot is of.
#[derive(Clone, Copy)]
enum Of {
    Type(usize),
    Object(usize, i64),
    /// `super`: the parent's, of an instance of this struct.
    Super(usize, usize, i64),
}

/// The structs, interfaces and modules of a program.
pub(super) fn types(items: &[TopLevel], scope: &str, file: Option<&Rc<str>>, out: &mut Vec<TypeCode>) {
    for item in items {
        let (name, access, kind, extends, members) = match item {
            TopLevel::Library(l) => {
                types(&l.items, &format!("{scope}{}.", l.name), file, out);
                continue;
            }
            TopLevel::Struct(s) => {
                let array = s.extends.as_deref() == Some("array");
                (&s.name, s.modifiers.access, if array { Kind::Array } else { Kind::Struct }, s.extends.clone().filter(|_| !array), &s.members)
            }
            TopLevel::Interface(t) => (&t.name, t.modifiers.access, Kind::Interface, None, &t.members),
            TopLevel::Module(t) => (&t.name, t.modifiers.access, Kind::Module, None, &t.members),
            i => {
                i.static_if_items().for_each(|i| types(std::slice::from_ref(i), scope, file, out));
                continue;
            }
        };
        let full = format!("{scope}{name}");
        let mut t = TypeCode { name: full.clone(), scope: scope.into(), plain: name.clone(), access, kind, extends, fields: Vec::new(), methods: Vec::new(), implements: Vec::new() };
        for m in all_members(members) {
            match m {
                StructMember::Field(g) => t.fields.push(Rc::new(g.clone())),
                StructMember::Method(m) => {
                    if let Some(body) = &m.body {
                        t.methods.push(Func::new(format!("{full}.{}", m.sig.name), scope, FunctionDecl { sig: m.sig.clone(), body: body.clone() }, file));
                    }
                }
                StructMember::Implement { name, .. } => t.implements.push(name.clone()),
                StructMember::StaticIf { .. } => {}
            }
        }
        out.push(t);
    }
}

/// The structs' methods of a program, by their scopes', structs' and own
/// names.
pub(super) fn methods(items: &[TopLevel], scope: &str, out: &mut Vec<(String, FunctionDecl)>) {
    for item in items {
        match item {
            TopLevel::Library(l) => methods(&l.items, &format!("{scope}{}.", l.name), out),
            TopLevel::Struct(s) => {
                for m in all_members(&s.members) {
                    if let StructMember::Method(m) = m
                        && let Some(body) = &m.body
                    {
                        out.push((format!("{scope}{}.{}", s.name, m.sig.name), FunctionDecl { sig: m.sig.clone(), body: body.clone() }));
                    }
                }
            }
            i => i.static_if_items().for_each(|i| methods(std::slice::from_ref(i), scope, out)),
        }
    }
}

/// The structs' methods of a program as its own, with no modules'; a
/// child's allocating calls its parent's `create`.
pub(super) fn own_methods(items: &[TopLevel]) -> Vec<Func> {
    let mut all = Vec::new();
    types(items, "", None, &mut all);
    let mut out = Vec::new();
    for t in all.into_iter().filter(|t| t.kind != Kind::Module) {
        out.extend(t.methods.into_iter().map(|mut f| {
            if t.extends.is_some() && f.calls.contains("allocate") {
                Rc::make_mut(&mut f.calls).insert("create".into());
            }
            f
        }));
    }
    out
}

/// The libraries of a program, for `LIBRARY_X`.
pub(super) fn libraries(items: &[TopLevel], out: &mut Vec<String>) {
    out.extend(items.iter().filter_map(|i| if let TopLevel::Library(l) = i { (!l.scope).then(|| l.name.clone()) } else { None }));
}

/// What a body sets, by their names.
pub(super) fn sets(body: &[Stmt], out: &mut HashSet<String>) {
    for s in body {
        match s {
            Stmt::Set { name, .. } | Stmt::SetMember { target: Expr { kind: ExprKind::Member(_, name), .. }, .. } => {
                out.insert(name.clone());
            }
            Stmt::If { branches, else_branch, .. } | Stmt::StaticIf { branches, else_branch, .. } => {
                branches.iter().for_each(|b| sets(&b.1, out));
                else_branch.iter().for_each(|b| sets(b, out));
            }
            Stmt::Loop { body, .. } => sets(body, out),
            Stmt::Debug { stmt, .. } => sets(std::slice::from_ref(stmt), out),
            // What a hashtable keeps, by its variable.
            Stmt::Call { name, args, .. } if name.starts_with("Save") && super::tables::saves(name) => {
                if let Some(ExprKind::Var(of) | ExprKind::Member(_, of)) = args.first().map(|a| &a.kind) {
                    out.insert(format!("{of}[]"));
                }
            }
            _ => {}
        }
    }
}

/// What's set by functions that aren't `at` nor called from it (by their
/// names).
pub(super) fn elsewhere(all: &[Func], at: usize) -> HashSet<&str> {
    let mut named: HashMap<&str, Vec<usize>> = HashMap::new();
    for (i, f) in all.iter().enumerate() {
        named.entry(&f.f.sig.name).or_default().push(i);
    }
    let mut come = vec![false; all.len()];
    let mut next = vec![at];
    come[at] = true;
    while let Some(i) = next.pop() {
        for &c in all[i].calls.iter().filter_map(|n| named.get(n.strip_prefix("function ").map_or(n.as_str(), |f| f.rsplit('.').next().unwrap_or(f)))).flatten() {
            if !come[c] {
                come[c] = true;
                next.push(c);
            }
        }
    }
    all.iter().zip(come).filter(|(_, come)| !come).flat_map(|(f, _)| f.sets.iter().map(String::as_str).filter(|s| s.starts_with("bj_") || f.file.as_deref() != Some(super::BLIZZARD))).collect()
}

impl Types {
    /// The project's, their methods put after its functions.
    pub(super) fn of<'c>(code: impl Iterator<Item = &'c TypeCode>, functions: &mut Vec<Func>) -> Types {
        let code: Vec<&TypeCode> = code.collect();
        let mut out = Types::default();
        for t in &code {
            out.all.push(Type { name: t.name.clone(), scope: t.scope.clone(), plain: t.plain.clone(), access: t.access, kind: t.kind, parent: None, fields: HashMap::new(), methods: HashMap::new() });
        }
        for (i, t) in code.iter().enumerate() {
            let parent = t.extends.as_ref().and_then(|p| out.named(p, None, &t.scope)).filter(|p| *p != i && !matches!(out.all[*p].kind, Kind::Module | Kind::Array));
            out.all[i].parent = parent;
            if t.kind == Kind::Module {
                continue;
            }
            // Its own, then its modules', theirs.
            let mut from = vec![i];
            let mut at = 0;
            while at < from.len() {
                let m = code[from[at]];
                for f in &m.fields {
                    out.all[i].fields.entry(f.name.clone()).or_insert_with(|| (f.clone(), m.scope.clone()));
                }
                for f in &m.methods {
                    if !out.all[i].methods.contains_key(&f.f.sig.name) {
                        out.all[i].methods.insert(f.f.sig.name.clone(), functions.len());
                        functions.push(Func { name: format!("{}.{}", t.name, f.f.sig.name), class: Some(i), ..f.clone() });
                    }
                }
                for name in &m.implements {
                    if let Some(m) = out.lookup(name, &m.scope, |t| t.kind == Kind::Module).filter(|m| !from.contains(m)) {
                        from.push(m);
                    }
                }
                at += 1;
            }
        }
        out
    }

    /// What a name is in a scope: that scope's, those around it, anyone's.
    fn lookup(&self, name: &str, scope: &str, yes: impl Fn(&Type) -> bool) -> Option<usize> {
        let find = |is: &dyn Fn(&Type) -> bool| self.all.iter().position(|t| yes(t) && is(t));
        let mut at = scope;
        while !at.is_empty() {
            if let Some(t) = find(&|t| t.plain == name && *t.scope == *at) {
                return Some(t);
            }
            at = at[..at.len() - 1].rfind('.').map_or("", |i| &at[..=i]);
        }
        find(&|t| t.plain == name && t.access != Access::Private).or_else(|| find(&|t| t.access == Access::Public && t.name.replace('.', "_") == name))
    }

    /// The struct (interface) of a type's name, `thistype` the method's.
    pub(super) fn named(&self, name: &str, class: Option<usize>, scope: &str) -> Option<usize> {
        if name == "thistype" { class } else { self.lookup(name, scope, |t| t.kind != Kind::Module) }
    }

    /// A struct, its parent, its parent's.
    fn line(&self, class: usize) -> Vec<usize> {
        let mut out = vec![class];
        while let Some(p) = self.all[out[out.len() - 1]].parent.filter(|p| !out.contains(p)) {
            out.push(p);
        }
        out
    }

    fn root(&self, class: usize) -> usize {
        self.line(class).pop().unwrap_or(class)
    }

    /// The struct that has a field, its own or its parent's.
    pub(super) fn field(&self, class: usize, name: &str) -> Option<usize> {
        self.line(class).into_iter().find(|c| self.all[*c].fields.contains_key(name))
    }

    pub(super) fn method(&self, class: usize, name: &str) -> Option<usize> {
        self.line(class).into_iter().find_map(|c| self.all[c].methods.get(name).copied())
    }

    /// An instance new.
    fn made(&mut self, class: usize) -> Val {
        let n = self.made.entry(self.root(class)).or_default();
        *n += 1;
        Val::Object(class, *n)
    }

    /// One there was before: nothing known of it.
    pub(super) fn given(&mut self, class: usize) -> Val {
        let v = self.made(class);
        if let Val::Object(_, id) = v {
            self.given.insert((self.root(class), id));
        }
        v
    }
}

impl Run<'_> {
    /// A value put into what's of type `ty`: a number is an instance where
    /// a struct is wanted, a whole number a real one where a real is.
    pub(super) fn typed(&self, ty: &str, class: Option<usize>, scope: &str, v: Option<Val>) -> Option<Val> {
        match v? {
            Val::Int(i) if ty == "real" => Some(Val::Real(i as f64)),
            Val::Int(i) => Some(self.types.named(ty, class, scope).map_or(Val::Int(i), |t| Val::Object(t, i))),
            v => Some(v),
        }
    }

    /// What a type's variable never set is.
    pub(super) fn none_of(&self, ty: &str, class: Option<usize>, scope: &str) -> Option<Val> {
        Some(match ty {
            "integer" => Val::Int(0),
            "real" => Val::Real(0.0),
            "boolean" => Val::Bool(false),
            "string" => Val::Text(String::new()),
            // Each another number.
            "key" => {
                self.keys.set(self.keys.get() + 1);
                Val::Int(self.keys.get())
            }
            _ => self.types.named(ty, class, scope).map_or(Val::Null, |t| Val::Object(t, 0)),
        })
    }

    fn class(&self) -> Option<usize> {
        self.scopes.last().and_then(|s| s.class)
    }

    /// What a field is kept as, its struct: `name` with its index.
    fn key(&self, class: usize, id: i64, name: &str) -> Option<(usize, String)> {
        let (plain, index) = name.split_at(name.find('[').unwrap_or(name.len()));
        let c = self.types.field(class, plain)?;
        let whose = if self.types.all[c].fields[plain].0.modifiers.is_static { String::new() } else { format!("#{id}") };
        Some((c, format!("{}.{plain}{whose}{index}", self.types.all[c].name)))
    }

    /// A field's value; None: the struct has none of the name.
    fn field(&mut self, class: usize, id: i64, name: &str) -> Option<Option<Val>> {
        let (c, key) = self.key(class, id, name)?;
        if let Some(v) = self.globals.get(&key) {
            return Some(v.clone());
        }
        let plain = name.split('[').next().unwrap_or(name);
        let (decl, scope) = self.types.all[c].fields[plain].clone();
        let of = format!("{}.{plain}", self.types.all[c].name);
        if decl.is_array && plain == name {
            return Some(None);
        }
        let root = self.types.root(class);
        let is_new = !decl.modifiers.is_static && id > 0 && id <= self.types.made.get(&root).copied().unwrap_or(0);
        if is_new && !self.types.given.contains(&(root, id)) {
            // As it's allocated: no one else has set it.
            let v = match &decl.initializer {
                _ if self.forgotten.contains(&of) => None,
                Some(e) => {
                    self.scopes.push(Scope { library: scope.to_string(), class: Some(c), from: self.scopes.last().and_then(|s| s.from.clone()), ..Scope::default() });
                    let v = if self.scopes.len() < super::DEEP { self.value(e, decl.line) } else { None };
                    self.scopes.pop();
                    self.typed(&decl.type_name, Some(c), &scope, v)
                }
                None => self.none_of(&decl.type_name, Some(c), &scope),
            };
            self.globals.insert(key, v.clone());
            return Some(v);
        }
        if is_new || !decl.modifiers.is_static && (id == 0 || self.types.all[c].kind != Kind::Array) {
            return Some(None);
        }
        Some(self.initial(&key, &of, &decl, &scope, Some(c)))
    }

    fn put_field(&mut self, class: usize, id: i64, name: &str, v: Option<Val>) -> bool {
        let Some((c, key)) = self.key(class, id, name) else { return false };
        let (decl, scope) = self.types.all[c].fields[name.split('[').next().unwrap_or(name)].clone();
        let v = self.typed(&decl.type_name, Some(c), &scope, v);
        let frame = if let Some(Val::Frame(f)) = &v { Some(f.clone()) } else { None };
        if !self.events.playing && (frame.is_some() || decl.type_name == "framehandle") {
            let id = if decl.modifiers.is_static { 0 } else { id };
            let private = decl.modifiers.access == Access::Private;
            self.out.held.push(Held { top: self.top, class: c, root: self.types.root(c), id, name: name.into(), private, frame, of: None, sees: false, family: Vec::new() });
        }
        self.globals.insert(key, v);
        true
    }

    /// The instance a name alone in a method is of (0: its struct's only).
    fn whose(&self) -> Option<(usize, i64)> {
        let s = self.scopes.last()?;
        let class = s.class?;
        Some(if let Some(Some(Val::Object(_, id))) = s.vars.get("this") { (class, *id) } else { (class, 0) })
    }

    pub(super) fn own_field(&mut self, name: &str) -> Option<Option<Val>> {
        let (class, id) = self.whose()?;
        self.field(class, id, name)
    }

    pub(super) fn put_own_field(&mut self, name: &str, v: Option<Val>) -> bool {
        self.whose().is_some_and(|(class, id)| self.put_field(class, id, name, v))
    }

    /// A field that may have been set, whose isn't known.
    pub(super) fn forget_member(&mut self, name: &str) {
        let end = format!(".{name}");
        self.globals.iter_mut().filter(|(k, _)| k.split(['#', '[']).next().is_some_and(|k| k.ends_with(&end))).for_each(|(_, v)| *v = None);
        let of: Vec<String> = self.types.all.iter().filter(|t| t.fields.contains_key(name)).map(|t| format!("{}{end}", t.name)).collect();
        self.forgotten.extend(of);
    }

    fn type_named(&self, name: &str) -> Option<usize> {
        self.types.named(name, self.class(), self.scopes.last().map_or("", |s| &s.library))
    }

    fn of(&mut self, e: &Expr, line: usize) -> Option<Of> {
        match &e.kind {
            ExprKind::ThisType => return self.class().map(Of::Type),
            ExprKind::Super => {
                let class = self.class()?;
                let Some(Some(Val::Object(c, id))) = self.var("this") else { return None };
                return Some(Of::Super(self.types.all[class].parent?, c, id));
            }
            ExprKind::Var(name) => {
                if let Some(t) = self.type_named(name)
                    && self.var(name).is_none()
                {
                    return Some(Of::Type(t));
                }
            }
            _ => {}
        }
        if let Some(Val::Object(c, id)) = self.value(e, line) { Some(Of::Object(c, id)) } else { None }
    }

    /// The instances a struct's `delegate` fields have.
    fn delegates(&mut self, class: usize, id: i64) -> Vec<(usize, i64)> {
        let names: Vec<String> = self.types.line(class).iter().flat_map(|c| self.types.all[*c].fields.values()).filter(|f| f.0.modifiers.is_delegate).map(|f| f.0.name.clone()).collect();
        names.iter().filter_map(|n| if let Some(Some(Val::Object(c, i))) = self.field(class, id, n) { Some((c, i)) } else { None }).collect()
    }

    /// Its method run with values.
    fn operator(&mut self, of: Of, name: &str, v: Vec<Option<Val>>, line: usize) -> Option<Option<Val>> {
        let (class, this) = match of {
            Of::Type(c) => (c, None),
            Of::Object(c, id) => (c, Some(Val::Object(c, id))),
            Of::Super(c, d, id) => (c, Some(Val::Object(d, id))),
        };
        let f = self.types.method(class, name)?;
        let this = this.filter(|_| !self.functions[f].f.sig.modifiers.is_static);
        Some(self.run(f, v, Vec::new(), line, this))
    }

    /// `of.name`, with an array's index.
    pub(super) fn member(&mut self, of: &Expr, name: &str, index: Option<i64>, line: usize) -> Option<Val> {
        // `S.m.exists`.
        if let ("exists", ExprKind::Member(s, m)) = (name, &of.kind)
            && let Some(Of::Type(c)) = self.of(s, line)
        {
            return Some(Val::Bool(self.types.method(c, m).is_some()));
        }
        let of = self.of(of, line)?;
        self.member_of(of, name, index, line, 0)
    }

    fn member_of(&mut self, of: Of, name: &str, index: Option<i64>, line: usize, deep: usize) -> Option<Val> {
        let (Of::Type(class) | Of::Object(class, _) | Of::Super(class, ..)) = of;
        let id = if let Of::Object(_, id) | Of::Super(_, _, id) = of { id } else { 0 };
        if let Some(c) = self.types.field(class, name) {
            let array = self.types.all[c].fields[name].0.is_array;
            return match index {
                Some(i) if array => self.field(class, id, &format!("{name}[{i}]"))?,
                Some(i) => {
                    let Some(Val::Object(c, id)) = self.field(class, id, name)? else { return None };
                    self.operator(Of::Object(c, id), "operator []", vec![Some(Val::Int(i))], line)?
                }
                None => self.field(class, id, name)?,
            };
        }
        if let Some(v) = self.operator(of, &format!("operator {name}"), Vec::new(), line) {
            let Some(i) = index else { return v };
            let Some(Val::Object(c, id)) = v else { return None };
            return self.operator(Of::Object(c, id), "operator []", vec![Some(Val::Int(i))], line)?;
        }
        let delegates = if deep < 8 { self.delegates(class, id) } else { Vec::new() };
        delegates.into_iter().find_map(|(c, i)| self.member_of(Of::Object(c, i), name, index, line, deep + 1))
    }

    /// `name[i]`: an array's element, an array struct's instance, a
    /// struct's `operator []`.
    pub(super) fn element(&mut self, name: &str, i: i64, line: usize) -> Option<Val> {
        match self.var(name) {
            None => {
                let t = self.type_named(name)?;
                if self.types.method(t, "operator []").is_some_and(|f| self.functions[f].f.sig.modifiers.is_static) {
                    return self.operator(Of::Type(t), "operator []", vec![Some(Val::Int(i))], line)?;
                }
                Some(Val::Object(t, i))
            }
            Some(Some(Val::Object(c, id))) => self.operator(Of::Object(c, id), "operator []", vec![Some(Val::Int(i))], line)?,
            Some(_) => self.var(&format!("{name}[{i}]"))?,
        }
    }

    /// An element of what isn't a name.
    pub(super) fn index(&mut self, of: &Expr, i: i64, line: usize) -> Option<Val> {
        if let ExprKind::Member(of, name) = &of.kind {
            return self.member(of, name, Some(i), line);
        }
        let of = self.of(of, line)?;
        self.operator(of, "operator []", vec![Some(Val::Int(i))], line)?
    }

    /// `set name[i] = v` of what isn't an array: a struct's `operator []=`.
    pub(super) fn set_element(&mut self, name: &str, i: i64, v: Option<Val>, line: usize) -> bool {
        let of = match self.var(name) {
            Some(Some(Val::Object(c, id))) => Of::Object(c, id),
            None => match self.type_named(name) {
                Some(t) => Of::Type(t),
                None => return false,
            },
            _ => return false,
        };
        self.operator(of, "operator []=", vec![Some(Val::Int(i)), v], line);
        true
    }

    /// `set a.b = v`, `set a.b[i] = v`.
    pub(super) fn set_member(&mut self, target: &Expr, index: Option<&Expr>, op: Option<BinOp>, value: &Expr, line: usize) {
        let ExprKind::Member(of, name) = &target.kind else { return };
        let of = self.of(of, line);
        let index = index.map(|i| self.value(i, line).map(Val::plain));
        let mut v = self.value(value, line);
        if self.stopped() {
            return;
        }
        let index = match index {
            None => None,
            Some(Some(Val::Int(i))) => Some(i),
            Some(_) => return self.forget_member(name),
        };
        let Some(of) = of else { return self.forget_member(name) };
        if let Some(op) = op {
            v = self.member_of(of, name, index, line, 0).zip(v).and_then(|(a, b)| binary(op, a, b));
        }
        self.set_of(of, name, index, v, line, 0);
    }

    fn set_of(&mut self, of: Of, name: &str, index: Option<i64>, v: Option<Val>, line: usize, deep: usize) -> bool {
        let (Of::Type(class) | Of::Object(class, _) | Of::Super(class, ..)) = of;
        let id = if let Of::Object(_, id) | Of::Super(_, _, id) = of { id } else { 0 };
        if let Some(c) = self.types.field(class, name) {
            let array = self.types.all[c].fields[name].0.is_array;
            return match index {
                Some(i) if array => self.put_field(class, id, &format!("{name}[{i}]"), v),
                Some(i) => {
                    if let Some(Some(Val::Object(c, id))) = self.field(class, id, name) {
                        self.operator(Of::Object(c, id), "operator []=", vec![Some(Val::Int(i)), v], line);
                    }
                    true
                }
                None => self.put_field(class, id, name, v),
            };
        }
        if index.is_none() && self.operator(of, &format!("operator {name}="), vec![v.clone()], line).is_some() {
            return true;
        }
        let delegates = if deep < 8 { self.delegates(class, id) } else { Vec::new() };
        delegates.into_iter().any(|(c, i)| self.set_of(Of::Object(c, i), name, index, v.clone(), line, deep + 1))
    }

    /// `name(args)` in a struct's method; None: the struct has none such.
    pub(super) fn own_method(&mut self, name: &str, args: &[Expr], line: usize) -> Option<Option<Val>> {
        let class = self.class()?;
        if self.types.method(class, name).is_none() && name != "allocate" {
            return None;
        }
        let this = self.scopes.last().is_some_and(|s| s.vars.contains_key("this"));
        let span = Span { start_line: line, start_col: 1, end_line: line, end_col: 1 };
        let of = Expr { kind: if this { ExprKind::This } else { ExprKind::ThisType }, span };
        Some(self.method_call(&of, name, args, line))
    }

    /// `of.name(args)`.
    pub(super) fn method_call(&mut self, of: &Expr, name: &str, args: &[Expr], line: usize) -> Option<Val> {
        // `S.m.evaluate(...)`, `F.execute(...)`: called.
        if let "evaluate" | "execute" = name {
            let ends = (name == "evaluate").then_some("what's evaluated");
            match &of.kind {
                ExprKind::Member(of, m) => return self.apart(ends, |run| run.method_call(of, m, args, line)),
                ExprKind::Var(f) if self.var(f).is_none() && self.function(f).is_some() => return self.apart(ends, |run| run.call(f, args, line, true)),
                _ => {}
            }
        }
        let own = matches!(of.kind, ExprKind::This);
        let Some(of) = self.of(of, line) else {
            if self.functions.iter().zip(&self.touching).any(|(f, t)| *t && f.class.is_some() && f.f.sig.name == name) {
                self.note(line, &format!("whose {name} isn't known without the game: not run here"));
            }
            // What it might set isn't known after it.
            let functions = self.functions;
            functions.iter().filter(|f| f.class.is_some() && f.f.sig.name == name).for_each(|f| f.sets.iter().for_each(|s| self.forget_member(s)));
            return None;
        };
        let given = args.iter().map(|a| self.said(a, line)).collect();
        let v = args.iter().map(|a| self.value(a, line)).collect();
        if self.stopped() {
            return None;
        }
        self.method_of(of, own, name, (v, given), line, 0)
    }

    #[allow(clippy::type_complexity)]
    fn method_of(&mut self, of: Of, own: bool, name: &str, (v, given): (Vec<Option<Val>>, Vec<Option<super::Said>>), line: usize, deep: usize) -> Option<Val> {
        let (class, this) = match of {
            Of::Type(c) => (c, None),
            Of::Object(c, id) => (c, Some(Val::Object(c, id))),
            Of::Super(c, d, id) => (c, Some(Val::Object(d, id))),
        };
        // `this.m()`: the struct's own, where no child's takes its place.
        let here = self.class().filter(|_| own).and_then(|c| self.types.all[c].methods.get(name).copied()).filter(|f| !self.functions[*f].f.sig.modifiers.is_stub);
        // `create` isn't a parent's.
        let f = here.or_else(|| if name == "create" { self.types.all[class].methods.get(name).copied() } else { self.types.method(class, name) });
        if let Some(f) = f {
            let this = this.filter(|_| !self.functions[f].f.sig.modifiers.is_static);
            return self.run(f, v, given, line, this);
        }
        match (name, &this) {
            ("create" | "allocate", _) => {
                // A child's is its parent's `create`, its own then.
                let parent = self.types.all[class].parent.filter(|p| self.types.all[*p].kind == Kind::Struct);
                let Some(p) = parent else { return Some(self.types.made(class)) };
                let Some(Val::Object(_, id)) = self.method_of(Of::Type(p), false, "create", (v, given), line, deep + 1) else { return None };
                return Some(Val::Object(class, id));
            }
            ("destroy", Some(this)) => {
                for c in self.types.line(class) {
                    if let Some(&f) = self.types.all[c].methods.get("onDestroy") {
                        self.run(f, Vec::new(), Vec::new(), line, Some(this.clone()));
                    }
                }
                return None;
            }
            _ => {}
        }
        let Some(Val::Object(_, id)) = this else { return None };
        let delegates = if deep < 8 { self.delegates(class, id) } else { Vec::new() };
        let (c, i) = delegates.into_iter().find(|(c, _)| self.types.method(*c, name).is_some())?;
        self.method_of(Of::Object(c, i), false, name, (v, given), line, deep + 1)
    }
}
