use super::*;

#[test]
fn a_text_of_another_size_is_an_error() {
    let dir = std::env::temp_dir().join(format!("wc3-server-paint-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("war3map.w3e"), crate::terrain::tests::terrain().to_bytes().unwrap()).unwrap();
    let file = dir.join("war3map.wpm.bni");
    let errors = |text: &str| diagnostics(Some(&file), &bni_rs::parse_text(text)).into_iter().map(|e| (e.line, e.message)).collect::<Vec<_>>();
    assert_eq!(errors("[wpm]\nwidth=4\nheight=4\n[set no walking]\n1=2\n"), []);
    let e = errors("// mine\n[wpm]\nwidth=8\nheight=4\n");
    assert!(e.len() == 1 && e[0].0 == 2 && e[0].1.contains("the terrain has 4 by 4"), "{e:?}");
    assert_eq!(errors("[wpm]\nwidth=4\nheight=4\n[set no walking]\n9=2\n")[0].0, 5);
    assert!(diagnostics(Some(&dir.join("war3map.w3r")), &bni_rs::parse_text("[wpm]\n")).is_empty());
    std::fs::remove_dir_all(&dir).unwrap();
}
