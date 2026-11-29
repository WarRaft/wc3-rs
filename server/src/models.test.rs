use super::*;

const MDL: &str = "Version {\n\tFormatVersion 800,\n}\nModel \"Box\" {\n\tBlendTime 150,\n}\n";

#[test]
fn a_model_both_ways() {
    let bytes = convert(TO_BYTES, "Box.mdx", MDL.as_bytes()).unwrap();
    assert!(bytes.starts_with(b"MDLX"));
    let text = String::from_utf8(convert(TO_TEXT, "Box.mdx", &bytes).unwrap()).unwrap();
    assert!(text.contains("Model \"Box\""), "{text}");
    assert_eq!(convert(TO_BYTES, "Box.mdx", text.as_bytes()).unwrap(), bytes);
    let e = convert(TO_BYTES, "Box.mdx", b"Version {\n\tFormatVersion 800,\n}\nModel \"Box\" {\n\tBlendTim 1,\n}\n").unwrap_err();
    assert!(e.contains("line 5"), "{e}");
    assert!(is_model_file(Path::new("a/Footman.MDX")) && !is_model_file(Path::new("a/Footman.mdl")));
}

#[test]
fn its_text_checked_and_highlighted() {
    let doc = crate::document::Document { language: crate::document::Language::Mdl, version: 1, text: "Model \"Box\" {\n\tBlendTim 1,\n}\n".into(), path: Some("Box.mdl".into()) };
    let diags = crate::analysis::diagnostics(&doc, None);
    assert_eq!(diags.len(), 1, "{diags:?}");
    assert_eq!(diags[0].range.start.line, 0);
    assert!(!crate::analysis::semantic_tokens(&doc, None).is_empty());
}
