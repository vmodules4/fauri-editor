//! Blender's add-on has the names it shares with the engine (`eng_contract`) as `contract.py`:
//! the file must be what the contract writes now. `ENG_BLESS=1` writes it.

#[test]
fn the_add_ons_contract_is_the_engines() {
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../blender/engine_export/contract.py");
    let wanted = eng_contract::python();
    if std::env::var_os("ENG_BLESS").is_some() {
        std::fs::write(&file, &wanted).unwrap();
    }
    let now = std::fs::read_to_string(&file).unwrap_or_default().replace("\r\n", "\n");
    assert!(now == wanted, "{} is behind engine/crates/eng-contract: ENG_BLESS=1 cargo test -p eng-session contract", file.display());
}
