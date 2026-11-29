use super::*;

/// A frame of 4 by 4, see-through but for the pixel at (x, y).
fn dot(x: u32, y: u32) -> Frame {
    let mut rgba = vec![0u8; 64];
    let at = ((y * 4 + x) * 4) as usize;
    rgba[at..at + 4].copy_from_slice(&[255, 0, 0, 255]);
    Frame { width: 4, height: 4, rgba }
}

#[test]
fn frames_as_pngs_a_sheet_and_a_gif() {
    let frames = vec![dot(1, 1), dot(2, 1), dot(2, 2)];
    let o = Options { format: Format::Png, fps: 10, crop: false, angles: 1 };
    let (files, _) = pack(frames.clone(), "Walk", o).unwrap();
    assert_eq!(files.iter().map(|f| f.0.as_str()).collect::<Vec<_>>(), ["Walk_000.png", "Walk_001.png", "Walk_002.png"]);
    assert_eq!(&files[0].1[..4], b"\x89PNG");
    // Cut to what they draw: 2 by 2.
    let (files, notes) = pack(frames.clone(), "Walk", Options { crop: true, ..o }).unwrap();
    assert!(notes[0].contains("2x2"), "{notes:?}");
    assert_eq!(&files[0].1[16..24], &[0, 0, 0, 2, 0, 0, 0, 2]);
    // A sheet: 2 by 2 of 4 by 4.
    let (files, notes) = pack(frames.clone(), "Walk", Options { format: Format::Sheet, ..o }).unwrap();
    assert_eq!((files[0].0.as_str(), &files[0].1[16..24]), ("Walk_sheet.png", &[0, 0, 0, 8, 0, 0, 0, 8][..]));
    assert!(notes[0].contains("2 by 2"), "{notes:?}");
    // Three angles of one frame each: a column.
    let (files, _) = pack(frames.clone(), "Walk", Options { format: Format::Sheet, angles: 3, ..o }).unwrap();
    assert_eq!(&files[0].1[16..24], &[0, 0, 0, 4, 0, 0, 0, 12]);
    let (files, _) = pack(frames, "Walk", Options { format: Format::Gif, ..o }).unwrap();
    assert_eq!((files[0].0.as_str(), &files[0].1[..6]), ("Walk.gif", &b"GIF89a"[..]));
    assert!(pack(vec![dot(0, 0), Frame { width: 2, height: 2, rgba: vec![0; 16] }], "x", o).is_err());
}
