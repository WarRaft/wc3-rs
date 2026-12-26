use super::*;

/// Every transition's script, each parameter at its range's end, is what
/// jvm's natives take.
#[test]
fn scripts_of_all_parse_and_call_jvms_natives() {
    let jvm = jass_rs::parse(&crate::jvm::script(None)).unwrap();
    let natives = jass_rs::names::Declarations::of(&jvm).functions;
    for t in gl_transitions::all() {
        let mut params = Map::new();
        for p in t.params() {
            let end = p.max.map_or(1.0, |m| m.to_string().parse::<f64>().unwrap());
            let v = match kind(p) {
                Some("vector") => json!([end, end]),
                Some("color") => json!([1, 2, 3, 4]),
                Some("boolean") => json!(true),
                Some(_) => json!(end),
                None => continue,
            };
            params.insert(p.name.into(), v);
        }
        for n in t.textures() {
            params.insert(n.to_string(), json!("Textures\\Wipe.blp"));
        }
        let s = code(&json!({"name": t.name(), "seconds": 1.5, "params": params})).unwrap_or_else(|e| panic!("{e}"));
        jass_rs::parse(&format!("function F takes nothing returns nothing\n{s}endfunction\n")).unwrap_or_else(|e| panic!("{}: {e:?}\n{s}", t.name()));
        for line in s.lines().filter_map(|l| l.strip_prefix("call ")) {
            let name = &line[..line.find('(').unwrap()];
            assert!(natives.contains_key(name), "{name}");
        }
    }
}

#[test]
fn a_script_says_what_is_not_the_default() {
    let of = |v: Value| code(&v);
    assert_eq!(
        of(json!({"name": "CircleIris", "seconds": 2, "params": {"center": [0.5, 0.75], "backColor": [255, 0, 0, 255]}, "language": "zinc"})).unwrap(),
        "ScreenFreeze();\n// What's changed out of sight goes here: the camera, the place.\nScreenTransitionName(\"CircleIris\");\nScreenTransitionTime(2);\nScreenTransitionVectorParam(\"center\", 0.5, 0.75);\nScreenTransitionColorParam(\"backColor\", 255, 0, 0, 255);\nScreenTransitionStart();\n"
    );
    assert!(!of(json!({"name": "CrossZoom", "params": {"strength": 0.4}})).unwrap().contains("Param"));
    assert!(of(json!({"name": "LumaWipe", "params": {"luma": "A\\B.blp"}})).unwrap().contains(r#"call ScreenTransitionTextureParam("luma", "A\\B.blp")"#));
    assert!(of(json!({"name": "crosszoom"})).unwrap_err().contains("CrossZoom?"));
    assert!(of(json!({"name": "CrossZoom", "params": {"strength": 5}})).unwrap_err().contains("0 to 1"));
    assert!(of(json!({"name": "CrossZoom", "params": {"strengh": 1}})).unwrap_err().contains("it has: strength"));
}

#[test]
fn all_have_shaders_and_are_found() {
    let all = catalogue();
    let all = all.as_array().unwrap();
    assert!(all.len() > 500 && all.iter().all(|t| t["glsl"].as_str().is_some_and(|g| g.contains("transition"))));
    assert!(found("zoom blur").iter().any(|t| t.name() == "CrossZoom"));
}
