use super::*;

#[test]
fn groups_written_and_read_back() {
    let groups = vec![
        Group { name: "Tower by the river".into(), things: vec![(0, 12), (1, 5), (0, 40)] },
        Group { name: "Empty".into(), things: vec![] },
    ];
    let text = write(&groups);
    assert!(text.contains("[Tower by the river]\ndoodads=12,40\nunits=5\n"), "{text}");
    // Read back: by file, each file's in the order written.
    let back = read(&text);
    assert_eq!(back[0].things, vec![(0, 12), (0, 40), (1, 5)]);
    assert_eq!(back[1], groups[1]);
}

#[test]
fn sections_of_one_name_are_one_and_bad_numbers_left_out() {
    let back = read("[A]\ndoodads=1,x,2\n[a]\ndoodads=2,3\nunits=7\n");
    assert_eq!(back, vec![Group { name: "A".into(), things: vec![(0, 1), (0, 2), (0, 3), (1, 7)] }]);
}

#[test]
fn a_name_a_section_holds() {
    assert_eq!(name("Wall [north]", &[]), "Wall north");
    assert_eq!(name("  ", &[]), "Group");
    assert_eq!(name("Tower", &["tower", "Tower 2"]), "Tower 3");
}
