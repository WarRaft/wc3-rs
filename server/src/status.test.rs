use super::*;

#[test]
fn quick_work_is_not_shown() {
    let start = Instant::now();
    let mut s = Steps::default();
    let id = s.push("Reading map A.w3x".into(), start);
    assert!(s.shown(start + Duration::from_millis(100)).is_empty());
    s.pop(id);
    assert!(s.shown(start + SHOW_AFTER * 2).is_empty());
}

#[test]
fn long_work_shows_its_steps_outermost_first() {
    let start = Instant::now();
    let mut s = Steps::default();
    let outer = s.push("Loading the workspace".into(), start);
    let inner = s.push("Reading map A.w3x".into(), start + Duration::from_millis(250));
    let later = start + SHOW_AFTER;
    assert_eq!(s.shown(later), ["Loading the workspace", "Reading map A.w3x"]);
    s.pop(inner);
    assert_eq!(s.shown(later), ["Loading the workspace"]);
    s.pop(outer);
    assert!(s.shown(later).is_empty());
}

#[test]
fn the_guard_ends_its_step() {
    let b = busy("a step of the guard test");
    drop(b);
    assert!(!steps().steps.iter().any(|(_, t)| t == "a step of the guard test"));
}
