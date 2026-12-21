use super::*;
use crate::objects::TO_BYTES;

#[test]
fn an_import_list_is_its_files_paths_and_isnt_written() {
    let import = |flags, path: &str| imp_rs::Import { flags, path: path.into() };
    let bytes = imp_rs::Imports { version: 1, files: vec![import(8, "Icon.blp"), import(13, "Armor\\Crab.mdx")] }.to_bytes().unwrap();
    let name = "/maps/x/war3map.imp";
    assert_eq!(convert(TO_TEXT, name, &bytes).unwrap(), b"war3mapImported\\Icon.blp\nArmor\\Crab.mdx\n");
    assert_eq!(convert(TO_TEXT, name, b"\x01").unwrap_err().split(':').next(), Some("Can't read war3map.imp"));
    assert!(convert(TO_BYTES, name, b"").is_err());
}
