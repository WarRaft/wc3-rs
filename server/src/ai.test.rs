use super::*;

const DATA: &str = "[TriggerConditions]\nOperatorCompareInteger=0,integer,ComparisonOperator,integer\n";

/// A small AI's text form, as `wai-rs` writes one.
const TEXT: &str = "[wai]\nversion=2\nname=\"Tiny\"\nrace=2\noptions=0x00000000\nworkers=opeo, opeo, ogre, ogre\nheroes=Obla, none, none\nhero_orders=100, 0, 0, 0, 0, 0\nskills=AOmi, AOcr, AOcr, AOwk, AOmi, AOww, AOcr, AOmi, AOwk, AOwk\nskills=AOmi, AOcr, AOcr, AOwk, AOmi, AOww, AOcr, AOmi, AOwk, AOwk\nskills=AOmi, AOcr, AOcr, AOwk, AOmi, AOww, AOcr, AOmi, AOwk, AOwk\nskills=AOmi, AOcr, AOcr, AOwk, AOmi, AOww, AOcr, AOmi, AOwk, AOwk\nskills=AOmi, AOcr, AOcr, AOwk, AOmi, AOww, AOcr, AOmi, AOwk, AOwk\nskills=AOmi, AOcr, AOcr, AOwk, AOmi, AOww, AOcr, AOmi, AOwk, AOwk\nskills=AOmi, AOcr, AOcr, AOwk, AOmi, AOww, AOcr, AOmi, AOwk, AOwk\nskills=AOmi, AOcr, AOcr, AOwk, AOmi, AOww, AOcr, AOmi, AOwk, AOwk\nskills=AOmi, AOcr, AOcr, AOwk, AOmi, AOww, AOcr, AOmi, AOwk, AOwk\nrepeat_waves=1\nminimum_forces=1\ninitial_delay=0\ngame_options=0x00000002\ngame_speed=3\nmap=\"\"\n\n[condition]\nindex=0\nname=\"Many\"\ntest=OperatorCompareInteger(\"1\", OperatorGreaterEq, \"2\")\n";

#[test]
fn text_to_bytes_and_back() {
    let functions = wtg_rs::TriggerData::parse(DATA);
    let bytes = convert(TO_BYTES, "a.wai", TEXT.as_bytes(), &functions).unwrap();
    let text = convert(TO_TEXT, "a.wai", &bytes, &functions).unwrap();
    assert_eq!(String::from_utf8(text).unwrap(), TEXT);
    // Without the functions' data: said why.
    assert!(convert(TO_TEXT, "a.wai", &bytes, &wtg_rs::TriggerData::default()).unwrap_err().contains("AIEditorData.txt"));
    let bad = TEXT.replace("race=2", "race=x");
    assert!(convert(TO_BYTES, "a.wai", bad.as_bytes(), &functions).unwrap_err().contains("isn't a number"));
    let doc = wai_rs::text::parse_bni(&bad);
    assert_eq!(diagnostics(Some(Path::new("a.wai")), &doc, &bad).len(), 1);
    assert!(diagnostics(Some(Path::new("a.ini")), &doc, &bad).is_empty());
}
