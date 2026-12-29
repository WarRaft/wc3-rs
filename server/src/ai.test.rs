use super::*;

const DATA: &str = "[TriggerConditions]\nOperatorCompareInteger=0,integer,ComparisonOperator,integer\n";

/// A small AI's text form, as `wai-rs` writes one.
pub(crate) const TEXT: &str = "[wai]\nversion=2\nname=\"Tiny\"\nrace=2\noptions=0x00000000\nworkers=opeo, opeo, ogre, ogre\nheroes=Obla, none, none\nhero_orders=100, 0, 0, 0, 0, 0\nskills=AOmi, AOcr, AOcr, AOwk, AOmi, AOww, AOcr, AOmi, AOwk, AOwk\nskills=AOmi, AOcr, AOcr, AOwk, AOmi, AOww, AOcr, AOmi, AOwk, AOwk\nskills=AOmi, AOcr, AOcr, AOwk, AOmi, AOww, AOcr, AOmi, AOwk, AOwk\nskills=AOmi, AOcr, AOcr, AOwk, AOmi, AOww, AOcr, AOmi, AOwk, AOwk\nskills=AOmi, AOcr, AOcr, AOwk, AOmi, AOww, AOcr, AOmi, AOwk, AOwk\nskills=AOmi, AOcr, AOcr, AOwk, AOmi, AOww, AOcr, AOmi, AOwk, AOwk\nskills=AOmi, AOcr, AOcr, AOwk, AOmi, AOww, AOcr, AOmi, AOwk, AOwk\nskills=AOmi, AOcr, AOcr, AOwk, AOmi, AOww, AOcr, AOmi, AOwk, AOwk\nskills=AOmi, AOcr, AOcr, AOwk, AOmi, AOww, AOcr, AOmi, AOwk, AOwk\nrepeat_waves=1\nminimum_forces=1\ninitial_delay=0\ngame_options=0x00000002\ngame_speed=3\nmap=\"\"\n\n[condition]\nindex=0\nname=\"Many\"\ntest=OperatorCompareInteger(\"1\", OperatorGreaterEq, \"2\")\n";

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

#[test]
fn a_condition_through_the_trigger_editor() {
    let data = concat!(
        "[TriggerTypes]\ninteger=0,1,1,WESTRING_TRIGTYPE_integer\nComparisonOperator=0,0,0,WESTRING_TRIGTYPE_ComparisonOperator\n",
        "[TriggerParams]\nOperatorGreaterEq=0,ComparisonOperator,\">=\",WESTRING_GE\nOperatorLess=0,ComparisonOperator,\"<\",WESTRING_LT\n",
        "[TriggerConditions]\nOperatorCompareInteger=0,integer,ComparisonOperator,integer\n_OperatorCompareInteger_Defaults=0,OperatorGreaterEq,0\n",
    );
    let ai = "[AIFunctions]\nGetGold=1,0,integer\nGetWood=1,0,integer\n";
    let strings = "[TriggerConditionStrings]\nOperatorCompareInteger=\"Integer Comparison\"\nOperatorCompareInteger=~Value,\" \",~Operator,\" \",~Value\n[AIFunctionStrings]\nGetGold=\"Current Gold Amount\"\nGetGold=\"Current gold amount\"\nGetWood=\"Current Lumber Amount\"\nGetWood=\"Current lumber amount\"\n";
    let names = crate::names::Names {
        ai_ui: wtg_rs::ui::Ui::parse(&wai_rs::trigger_data_with_ai(data, ai), &wai_rs::trigger_strings_with_ai(strings), &|k| k.to_string()),
        ai_functions: wai_rs::functions(data, ai),
        ..Default::default()
    };
    let test = "OperatorCompareInteger(GetGold(), OperatorGreaterEq, \"500\")";
    let view = condition(op::VIEW, test, &names);
    assert!(view.contains("Current gold amount") && view.contains("\"errors\":[]"), "{view}");
    // The first parameter's choices: the AI editor's functions among the calls.
    let choices = condition(op::CHOICES, &format!("{test}\n0"), &names);
    assert!(choices.contains("GetWood") && choices.contains("Current Lumber Amount"), "{choices}");
    // An edit: the parameter becomes another call; the test it makes.
    let edit = condition(op::EDIT, &format!("{test}\n{}\n0\ncall\nGetWood", crate::triggers::op::SET_PARAM), &names);
    assert_eq!(edit, r#"{"test":"OperatorCompareInteger(GetWood(), OperatorGreaterEq, \"500\")"}"#);
    let edit = condition(op::EDIT, &format!("{test}\n{}\n2\nvalue\n100", crate::triggers::op::SET_PARAM), &names);
    assert_eq!(edit, r#"{"test":"OperatorCompareInteger(GetGold(), OperatorGreaterEq, \"100\")"}"#);
    assert!(condition(op::CATALOG, test, &names).contains("OperatorCompareInteger"));
    assert!(condition(op::EDIT, &format!("{test}\n{}\n9\nvalue\n1", crate::triggers::op::SET_PARAM), &names).contains("error"));
}

#[test]
fn the_script_of_the_text() {
    let names = crate::names::Names::default();
    let answer = condition(op::SCRIPT, &format!("Sun Nov 29 10:44:57 2026\n{TEXT}"), &names);
    assert!(answer.starts_with("{\"script\":\"//====") && answer.contains("//   Date: Sun Nov 29 10:44:57 2026") && answer.contains("set gCond_Many = "), "{answer}");
    assert!(condition(op::SCRIPT, "now\n[wai]\nrace=x\n", &names).contains("isn't a number"));
}
