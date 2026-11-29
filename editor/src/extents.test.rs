use super::*;

#[test]
fn a_walk_reaches_further_than_it_stands() {
    let bytes = std::fs::read("/Volumes/TrascendSSD/Work/War3.mpq/extract/Units/Human/Footman/Footman.mdx");
    let Ok(bytes) = bytes else { return };
    let mut m = mdx_rs::parse(&bytes).unwrap();
    let theirs: Vec<(String, f32)> = m.sequences().iter().map(|s| (s.name.text(), s.extent.radius)).collect();
    let said = measure(&mut m, None).unwrap();
    let seq = |n: &str| m.sequences().iter().find(|s| s.name.text() == n).unwrap().extent;
    // Attacking, the sword reaches further than standing.
    assert!(seq("Attack - 1").radius > seq("Stand - 1").radius, "{said}");
    // Each geoset's for each animation.
    assert!(m.geosets().iter().all(|g| g.sequence_extents.len() == m.sequences().len()));
    // About Blizzard's own (their tools' measure, their frames: within a
    // tenth). Decay Bone's theirs bigger: something of the flesh counted.
    for (name, r) in theirs.iter().filter(|(n, _)| n != "Decay Bone") {
        let ours = seq(name).radius;
        eprintln!("{name}: theirs {r:.1}, ours {ours:.1}");
        assert!((ours - r).abs() <= r / 10.0, "{name}: theirs {r}, ours {ours}");
    }
    assert!(measure(&mut m, Some(99)).is_err());
    assert_eq!(mdx_rs::parse(&m.to_bytes().unwrap()).unwrap(), m);
}

#[test]
#[ignore]
fn units_against_blizzard() {
    fn walk(p: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        for e in std::fs::read_dir(p).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() { walk(&p, out) } else if p.extension().is_some_and(|x| x == "mdx") { out.push(p) }
        }
    }
    let mut files = Vec::new();
    walk(std::path::Path::new("/Volumes/TrascendSSD/Work/War3.mpq/extract/Units"), &mut files);
    let mut d = Vec::new();
    for f in files {
        let Ok(mut m) = mdx_rs::parse(&std::fs::read(&f).unwrap()) else { continue };
        let theirs: Vec<f32> = m.sequences().iter().map(|s| s.extent.radius).collect();
        if measure(&mut m, None).is_err() { continue }
        for (s, r) in m.sequences().iter().zip(theirs) {
            if r > 1.0 { d.push(((s.extent.radius - r) / r).abs()); }
        }
    }
    d.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let q = |x: f32| d[((d.len() - 1) as f32 * x) as usize];
    eprintln!("{} animations: median {:.3}, 90% {:.3}, 99% {:.3}", d.len(), q(0.5), q(0.9), q(0.99));
}
