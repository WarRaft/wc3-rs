//! The screen's transitions wc3-run's natives have (`ScreenTransitionName`
//! and the rest: its `src/game/screen.rs`), the gl-transitions crate's
//! (https://gl-transitions.com): the list of them with their parameters,
//! and the script that sets one. VS Code's Screen Transitions page (`wc3
//! transitions`) and MCP both come here.

use gl_transitions::{Param, ParamType, Transition, Value as Is};
use serde_json::{Map, Value, json};

/// Which native sets a parameter; none: the natives can't.
fn kind(p: &Param) -> Option<&'static str> {
    Some(match p.ty {
        ParamType::Float => "real",
        ParamType::Int => "integer",
        ParamType::Bool => "boolean",
        ParamType::Vec2 | ParamType::IVec2 => "vector",
        ParamType::Vec3 | ParamType::Vec4 if p.color => "color",
        _ => return None,
    })
}

fn whole(p: &Param) -> bool {
    matches!(p.ty, ParamType::Int | ParamType::IVec2 | ParamType::IVec3 | ParamType::IVec4)
}

/// A value's parts, a colour's 0 to 1 as the shader has it.
fn parts(v: &Is) -> Vec<f64> {
    // By its shortest decimal: 0.4, not 0.4000000059604645.
    let f = |x: f32| x.to_string().parse().unwrap_or(x as f64);
    match *v {
        Is::Float(a) => vec![f(a)],
        Is::Int(a) => vec![a as f64],
        Is::Bool(a) => vec![a as u8 as f64],
        Is::Vec2(a) => a.map(f).to_vec(),
        Is::Vec3(a) => a.map(f).to_vec(),
        Is::Vec4(a) => a.map(f).to_vec(),
        Is::IVec2(a) => a.map(f64::from).to_vec(),
        Is::IVec3(a) => a.map(f64::from).to_vec(),
        Is::IVec4(a) => a.map(f64::from).to_vec(),
        _ => Vec::new(),
    }
}

/// One transition: who made it, what it does, its parameters.
pub fn about(t: &Transition) -> Value {
    let params: Vec<Value> = t
        .params()
        .iter()
        .map(|p| {
            let number = |x: Option<f32>| x.and_then(|x| x.to_string().parse::<f64>().ok());
            json!({
                "name": p.name, "kind": kind(p), "type": p.ty.glsl_name(), "whole": whole(p), "default": parts(&p.default),
                "min": number(p.min), "max": number(p.max), "step": number(p.step), "description": p.description,
            })
        })
        .collect();
    json!({
        "name": t.name(), "author": t.author(), "license": t.license(), "description": t.description(),
        "tags": t.tags(), "preview": t.preview(), "textures": t.textures(), "params": params,
    })
}

/// All of them, each with its shader for WebGL 2 (`glsl`: its
/// `transition(uv)`, the page's own around it).
pub fn catalogue() -> Value {
    gl_transitions::all()
        .iter()
        .map(|t| {
            let mut a = about(t);
            a["glsl"] = json!(t.glsl3());
            a
        })
        .collect()
}

/// The transition `name`; not there: one spelt otherwise said.
pub fn named(name: &str) -> Result<&'static Transition, String> {
    gl_transitions::get(name).ok_or_else(|| {
        let near = gl_transitions::all().iter().find(|t| t.name().eq_ignore_ascii_case(name.trim()));
        format!("no transition {name:?}{}", near.map_or(String::new(), |t| format!(" ({}?)", t.name())))
    })
}

/// Those with every word of `query` in the name, the description or the tags.
pub fn found(query: &str) -> Vec<&'static Transition> {
    let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    let has = |t: &Transition| {
        let text = format!("{} {} {}", t.name(), t.description().unwrap_or(""), t.tags().join(" ")).to_lowercase();
        words.iter().all(|w| text.contains(w))
    };
    gl_transitions::all().iter().filter(|t| has(t)).collect()
}

/// A number in a script: four decimals at most.
fn number(x: f64) -> String {
    let s = format!("{x:.4}");
    match s.trim_end_matches('0').trim_end_matches('.') {
        "-0" => "0".into(),
        s => s.into(),
    }
}

fn string(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

/// The script that freezes the screen and goes from it by a transition.
/// `asked`: `name`; `seconds` (1); `params`: by name a number, a boolean,
/// `[x, y]`, a colour `[red, green, blue, alpha]` 0 to 255, a texture's
/// path; `language`: `jass` (also vJASS) or `zinc`. A parameter at its
/// default isn't written; one out of its range is an error (the game would
/// bring it to the range).
pub fn code(asked: &Value) -> Result<String, String> {
    let t = named(asked["name"].as_str().ok_or("`name`: which transition")?)?;
    let zinc = match asked["language"].as_str().unwrap_or("jass") {
        "jass" => false,
        "zinc" => true,
        o => return Err(format!("no language {o:?}: jass or zinc")),
    };
    let call = |native: &str, args: &[String]| match zinc {
        true => format!("{native}({});\n", args.join(", ")),
        false => format!("call {native}({})\n", args.join(", ")),
    };
    let none = Map::new();
    let params = match &asked["params"] {
        Value::Null => &none,
        Value::Object(m) => m,
        _ => return Err("`params`: an object, values by their names".into()),
    };
    if let Some(n) = params.keys().find(|n| t.param(n).is_none() && !t.textures().contains(&n.as_str())) {
        let all: Vec<&str> = t.params().iter().map(|p| p.name).chain(t.textures().iter().copied()).collect();
        return Err(format!("{} has no {n:?} (it has: {})", t.name(), if all.is_empty() { "none".into() } else { all.join(", ") }));
    }
    let mut out = call("ScreenFreeze", &[]);
    out += "// What's changed out of sight goes here: the camera, the place.\n";
    out += &call("ScreenTransitionName", &[string(t.name())]);
    let seconds = asked["seconds"].as_f64().unwrap_or(1.0);
    if !(0.0..=60.0).contains(&seconds) {
        return Err(format!("`seconds` {seconds}: 0 to 60"));
    }
    out += &call("ScreenTransitionTime", &[number(seconds)]);
    for p in t.params() {
        let Some(v) = params.get(p.name) else { continue };
        let wrong = |what: &str| format!("{}.{}: {what}, not {v}", t.name(), p.name);
        let kind = kind(p).ok_or_else(|| format!("{}.{}: a {}, no native sets it", t.name(), p.name, p.ty.glsl_name()))?;
        let given: Vec<f64> = match v {
            Value::Bool(b) => vec![*b as u8 as f64],
            Value::Number(n) => n.as_f64().into_iter().collect(),
            Value::Array(a) => a.iter().filter_map(Value::as_f64).collect(),
            _ => Vec::new(),
        };
        let mut default = parts(&p.default);
        let (native, count) = match kind {
            "vector" => ("ScreenTransitionVectorParam", 2),
            "color" => ("ScreenTransitionColorParam", 4),
            _ => ("ScreenTransitionRealParam", 1),
        };
        if given.len() != count {
            return Err(wrong(["a number", "[x, y]", "", "[red, green, blue, alpha]"][count - 1]));
        }
        let (lo, hi) = match kind {
            "color" => {
                default.resize(4, 1.0);
                default.iter_mut().for_each(|x| *x = (*x * 255.0).round());
                (Some(0.0), Some(255.0))
            }
            "boolean" => (Some(0.0), Some(1.0)),
            _ => (p.min, p.max),
        };
        if given.iter().any(|&x| lo.is_some_and(|m| (x as f32) < m) || hi.is_some_and(|m| (x as f32) > m)) {
            return Err(wrong(&format!("{} to {}", lo.unwrap_or(f32::MIN), hi.unwrap_or(f32::MAX))));
        }
        if (whole(p) || matches!(kind, "color" | "boolean")) && given.iter().any(|x| x.fract() != 0.0) {
            return Err(wrong("whole numbers"));
        }
        if given.iter().zip(&default).all(|(a, b)| (a - b).abs() < 0.00005) {
            continue;
        }
        let args: Vec<String> = [string(p.name)].into_iter().chain(given.iter().map(|&x| number(x))).collect();
        out += &call(native, &args);
    }
    for n in t.textures() {
        match params.get(*n) {
            None => {}
            Some(Value::String(path)) if path.is_empty() => {}
            Some(Value::String(path)) => out += &call("ScreenTransitionTextureParam", &[string(n), string(path)]),
            Some(v) => return Err(format!("{}.{n}: a texture's path, not {v}", t.name())),
        }
    }
    out += &call("ScreenTransitionStart", &[]);
    Ok(out)
}

#[cfg(test)]
#[path = "transitions.test.rs"]
mod tests;
