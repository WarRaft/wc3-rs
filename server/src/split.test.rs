use super::*;

const SCRIPT: &str = r#"globals
    integer udg_Wave = 0
    unit udg_Hero = null
    real udg_Shared = 0
    trigger gg_trg_Start_Wave = null
    trigger gg_trg_Hero_Dies = null
    trigger gg_trg_Gone = null
    rect gg_rct_Arena = null
    integer si__Missile_F = 0
    integer si__Missile_I = 0
    integer array s__Missile_speed
    boolean cj_true_bool = true
    timer MoveUnit_t = null
    integer Damage__count = 0
endglobals

function InitGlobals takes nothing returns nothing
    set udg_Wave = 0
endfunction

function CreateRegions takes nothing returns nothing
    set gg_rct_Arena = Rect(0, 0, 1, 1)
endfunction

function MoveUnit_Timer takes nothing returns nothing
    call PauseTimer(MoveUnit_t)
endfunction

function MoveUnit takes unit u returns nothing
    call TimerStart(MoveUnit_t, 0.03, true, function MoveUnit_Timer)
endfunction

function s__Missile_allocate takes nothing returns integer
    local integer this = si__Missile_F
    set s__Missile_speed[this] = 0
    return this
endfunction

function Damage__deal takes unit u returns nothing
    set Damage__count = Damage__count + 1
endfunction

function cj_helper takes nothing returns boolean
    return cj_true_bool
endfunction

function WaveUnitFilter takes nothing returns boolean
    return udg_Wave > 0
endfunction

//===========================================================================
// Trigger: Start Wave
//===========================================================================
function Trig_Start_Wave_Actions takes nothing returns nothing
    set udg_Wave = udg_Wave + 1
    set udg_Shared = 1
    call GroupEnumUnitsInRect(null, gg_rct_Arena, Filter(function WaveUnitFilter))
    call MoveUnit(null)
    call Trig_HeroDeath_Actions()
endfunction

function InitTrig_Start_Wave takes nothing returns nothing
    set gg_trg_Start_Wave = CreateTrigger()
    call TriggerAddAction(gg_trg_Start_Wave, function Trig_Start_Wave_Actions)
endfunction

function Trig_HeroDeath_Actions takes nothing returns nothing
    set udg_Hero = null
    set udg_Shared = 2
    call MoveUnit(null)
    call s__Missile_allocate()
    call Damage__deal(null)
endfunction

function InitTrig_Hero_Dies takes nothing returns nothing
    set gg_trg_Hero_Dies = CreateTrigger()
    call TriggerAddAction(gg_trg_Hero_Dies, function Trig_HeroDeath_Actions)
endfunction

function main takes nothing returns nothing
    call CreateRegions()
    call InitGlobals()
    call InitTrig_Start_Wave()
    call InitTrig_Hero_Dies()
endfunction
"#;

fn part<'a>(parts: &'a [Part], path: &str) -> &'a Part {
    parts.iter().find(|p| p.path == path).unwrap_or_else(|| panic!("no {path} in {:?}", parts.iter().map(|p| &p.path).collect::<Vec<_>>()))
}

#[test]
fn a_script_split_by_what_its_parts_are() {
    let parts = split(SCRIPT).unwrap();
    let paths: Vec<&str> = parts.iter().map(|p| p.path.as_str()).collect();
    assert_eq!(paths, ["cjass.j", "functions/MoveUnit.j", "globals.j", "libraries/Damage.j", "map.j", "structs/Missile.j", "triggers/Hero_Dies.j", "triggers/Start_Wave.j"]);

    // A trigger: its functions, its gg_trg_, the variables only it uses,
    // the filter only it calls; the comments above it.
    let t = &part(&parts, "triggers/Start_Wave.j").text;
    assert!(t.starts_with("integer udg_Wave = 0\ntrigger gg_trg_Start_Wave = null\n"), "{t}");
    assert!(t.contains("// Trigger: Start Wave\n//===========================================================================\nfunction Trig_Start_Wave_Actions"));
    assert!(t.contains("function WaveUnitFilter") && t.contains("function InitTrig_Start_Wave"));
    let d = &part(&parts, "triggers/Hero_Dies.j").text;
    assert!(d.contains("unit udg_Hero = null"));
    // Its action as its InitTrig_ gives it: its, though named otherwise
    // and called by another trigger too.
    assert!(d.contains("function Trig_HeroDeath_Actions"));
    // A trigger's variable left of one gone: the globals'.
    assert!(part(&parts, "globals.j").text.contains("gg_trg_Gone"));

    // Used by two triggers: its own file, its timer and callback with it.
    let m = &part(&parts, "functions/MoveUnit.j").text;
    assert!(m.contains("timer MoveUnit_t") && m.contains("function MoveUnit_Timer") && m.contains("function MoveUnit takes"));
    // Shared by two: the globals' file.
    assert!(part(&parts, "globals.j").text.contains("real udg_Shared"));
    // What the World Editor writes: the map's (its rects too).
    let map = &part(&parts, "map.j").text;
    assert!(map.contains("function main") && map.contains("function InitGlobals") && map.contains("rect gg_rct_Arena"));
    // JassHelper's struct, library; cJass's.
    assert!(part(&parts, "structs/Missile.j").text.contains("integer array s__Missile_speed"));
    assert!(part(&parts, "libraries/Damage.j").text.contains("Damage__count"));
    assert!(part(&parts, "cjass.j").text.contains("cj_true_bool"));

    // Nothing lost: every declaration once.
    let names = |src: &str| {
        // The parts are jass-vm's: globals with no block.
        let p = jass_rs::parse_with(src, jass_rs::lexer::Dialect::JassVm).unwrap();
        let mut n: Vec<String> = p.items.iter().flat_map(|t| match t {
            TopLevel::Globals(g) => g.iter().map(|g| g.name.clone()).collect(),
            TopLevel::Global(g) => vec![g.name.clone()],
            TopLevel::Function(f) => vec![f.sig.name.clone()],
            _ => vec![],
        }).collect();
        n.sort();
        n
    };
    let all: String = parts.iter().map(|p| p.text.as_str()).collect::<Vec<_>>().join("\n");
    assert_eq!(names(&all), names(SCRIPT));
    assert_eq!(parts.iter().map(|p| p.functions).sum::<usize>(), 13);
}

/// JassHelper's marks: what's between them is the library's, whatever its
/// name; a child struct (no `si__` of its own) and one only its actions
/// name are structs; every comment stays.
#[test]
fn jasshelpers_marks_children_and_comments() {
    let src = r#"// The map's header.
globals
//globals from antiSave:
    // How long.
    integer Wait = 1 // seconds
//endglobals from antiSave
    integer si__Base_F = 0
endglobals
//library antiSave:

// Left of a function gone.

function Free takes nothing returns nothing
endfunction
// scope inner begins
function inner___Exit takes nothing returns nothing
endfunction
// scope inner ends
//library antiSave ends
function s__Kid__allocate takes nothing returns integer
    return 0
endfunction
function s__Kid_make takes nothing returns nothing
endfunction
function sa__Only_show takes nothing returns boolean
    return true
endfunction
function s__Only_show takes nothing returns nothing
endfunction
// The end.
"#;
    let parts = split(src).unwrap();
    let paths: Vec<&str> = parts.iter().map(|p| p.path.as_str()).collect();
    assert_eq!(paths, ["libraries/antiSave.j", "libraries/inner.j", "structs/Base.j", "structs/Kid.j", "structs/Only.j"]);
    assert_eq!(
        part(&parts, "libraries/antiSave.j").text,
        "// The map's header.\n// How long.\ninteger Wait = 1 // seconds\n\n// Left of a function gone.\n\nfunction Free takes nothing returns nothing\nendfunction\n"
    );
    assert!(part(&parts, "structs/Only.j").text.ends_with("endfunction\n// The end.\n"));
}

#[test]
fn the_script_stays_and_its_line_endings_too() {
    let dir = std::env::temp_dir().join(format!("wc3-split-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("a.j");
    std::fs::write(&file, "function F takes nothing returns nothing\r\nendfunction\r\n").unwrap();
    split_file(&file, &dir.join("a"), false, false).unwrap();
    assert!(file.exists());
    assert_eq!(std::fs::read_to_string(dir.join("a/functions/F.j")).unwrap(), "function F takes nothing returns nothing\r\nendfunction\r\n");
    split_file(&file, &dir.join("a"), false, true).unwrap();
    assert!(!file.exists());
    let _ = std::fs::remove_dir_all(&dir);
}
